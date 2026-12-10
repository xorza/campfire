use std::fmt::Write as _;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::{Arc, Mutex};

use crate::driven_net::{DrivenNet, StreamReply};

const SERVICE: &str = "urn:schemas-upnp-org:service:WANIPConnection:1";

/// One SOAP action the fake router took: its name, and each argument's name and value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Call {
    pub(crate) action: String,
    args: Vec<(String, String)>,
}

/// What the fake router answers an action with: success, or a UPnP error code.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Answer {
    Done,
    Error(u16),
}

/// Whether a search reaches the router's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Searches {
    Answered,
    /// The router's answers never come, as a host firewall drops them.
    Dropped,
}

/// The UPnP router of a driven net: it answers the SSDP search, serves its device and service
/// descriptions, and answers each SOAP action with what its `answer` gives, keeping each call.
/// Its service offers `AddPortMapping`, `DeletePortMapping` and `GetExternalIPAddress`, and
/// `AddAnyPortMapping` too when it starts so, which reserves the port asked for with its lowest
/// bit flipped.
#[derive(Debug)]
pub(crate) struct FakeRouter {
    calls: Arc<Mutex<Vec<Call>>>,
}

impl Call {
    pub(crate) fn arg(&self, name: &str) -> &str {
        &self
            .args
            .iter()
            .find(|(arg, _)| arg == name)
            .unwrap_or_else(|| panic!("{} takes {name}", self.action))
            .1
    }

    fn of(action: &str, body: &str) -> Self {
        let mut rest = body
            .split_once(&format!("{action} xmlns"))
            .and_then(|(_, rest)| rest.split_once('>'))
            .map_or("", |(_, rest)| rest);
        let mut args = Vec::new();
        while let Some((_, after)) = rest.split_once('<') {
            let Some((name, after)) = after.split_once('>') else {
                break;
            };
            if name.starts_with('/') {
                break;
            }
            let (value, after) = after.split_once('<').unwrap();
            let after = after.split_once('>').unwrap().1;
            args.push((name.to_owned(), value.to_owned()));
            rest = after;
        }
        Self {
            action: action.to_owned(),
            args,
        }
    }
}

impl FakeRouter {
    /// The address the router says it is reached at outside.
    pub(crate) const EXTERNAL_IP: Ipv4Addr = Ipv4Addr::new(203, 0, 113, 7);

    pub(crate) fn start(
        net: &DrivenNet,
        answer: impl FnMut(&Call) -> Answer + Send + 'static,
    ) -> Self {
        Self::launch(net, Searches::Answered, false, answer)
    }

    pub(crate) fn offering_add_any(
        net: &DrivenNet,
        answer: impl FnMut(&Call) -> Answer + Send + 'static,
    ) -> Self {
        Self::launch(net, Searches::Answered, true, answer)
    }

    /// A router whose answers to a search a host firewall drops: a search finds none, and its
    /// announcement names it.
    pub(crate) fn behind_a_firewall(
        net: &DrivenNet,
        answer: impl FnMut(&Call) -> Answer + Send + 'static,
    ) -> Self {
        Self::launch(net, Searches::Dropped, false, answer)
    }

    fn launch(
        net: &DrivenNet,
        searches: Searches,
        add_any: bool,
        mut answer: impl FnMut(&Call) -> Answer + Send + 'static,
    ) -> Self {
        let calls = Arc::new(Mutex::new(Vec::new()));
        net.serve_datagrams(DrivenNet::SSDP.into(), move |_| match searches {
            Searches::Answered => vec![
                format!(
                    "HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=120\r\nST: \
                     urn:schemas-upnp-org:device:InternetGatewayDevice:1\r\nUSN: \
                     uuid:fake\r\nLOCATION: http://{}/desc.xml\r\n\r\n",
                    DrivenNet::ROUTER
                )
                .into_bytes(),
            ],
            Searches::Dropped => Vec::new(),
        });
        net.serve_streams(DrivenNet::ROUTER, {
            let calls = Arc::clone(&calls);
            move |request| {
                let reply = Self::reply(request, add_any, &mut |call| {
                    let answer = answer(&call);
                    calls.lock().unwrap().push(call);
                    answer
                });
                StreamReply {
                    parts: vec![reply],
                    closes: true,
                }
            }
        });
        Self { calls }
    }

    /// The reply to the HTTP `request`: a description, or a SOAP action's.
    fn reply(request: &[u8], add_any: bool, answer: &mut impl FnMut(Call) -> Answer) -> Vec<u8> {
        let text = String::from_utf8_lossy(request);
        let (head, body) = text.split_once("\r\n\r\n").unwrap();
        let path = head.split(' ').nth(1).unwrap();
        let (status, content) = match path {
            "/desc.xml" => (200, Self::description()),
            "/scpd.xml" => (200, Self::service(add_any)),
            "/ctl" => {
                let action = head
                    .lines()
                    .find_map(|line| line.split_once('#'))
                    .map(|(_, action)| action.trim_end_matches('"'))
                    .unwrap()
                    .to_owned();
                let call = Call::of(&action, body);
                let reserved = (action == "AddAnyPortMapping")
                    .then(|| call.arg("NewExternalPort").parse::<u16>().unwrap() ^ 1);
                match answer(call) {
                    Answer::Done => {
                        let out = match (action.as_str(), reserved) {
                            ("GetExternalIPAddress", _) => format!(
                                "<NewExternalIPAddress>{}</NewExternalIPAddress>",
                                Self::EXTERNAL_IP
                            ),
                            (_, Some(port)) => {
                                format!("<NewReservedPort>{port}</NewReservedPort>")
                            }
                            _ => String::new(),
                        };
                        (
                            200,
                            Self::envelope(&format!(
                                r#"<u:{action}Response xmlns:u="{SERVICE}">{out}</u:{action}Response>"#
                            )),
                        )
                    }
                    Answer::Error(code) => (
                        500,
                        Self::envelope(&format!(
                            r#"<s:Fault><faultcode>s:Client</faultcode><faultstring>UPnPError</faultstring><detail><UPnPError xmlns="urn:schemas-upnp-org:control-1-0"><errorCode>{code}</errorCode><errorDescription>refused</errorDescription></UPnPError></detail></s:Fault>"#
                        )),
                    ),
                }
            }
            path => panic!("no resource at {path}"),
        };
        format!(
            "HTTP/1.1 {status} OK\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: \
             close\r\n\r\n{content}",
            content.len()
        )
        .into_bytes()
    }

    fn envelope(body: &str) -> String {
        format!(
            r#"<?xml version="1.0"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body>{body}</s:Body></s:Envelope>"#
        )
    }

    fn description() -> String {
        format!(
            r#"<?xml version="1.0"?><root xmlns="urn:schemas-upnp-org:device-1-0"><device><deviceType>urn:schemas-upnp-org:device:InternetGatewayDevice:1</deviceType><serviceList><service><serviceType>{SERVICE}</serviceType><serviceId>urn:upnp-org:serviceId:WANIPConn1</serviceId><SCPDURL>/scpd.xml</SCPDURL><controlURL>/ctl</controlURL><eventSubURL>/evt</eventSubURL></service></serviceList></device></root>"#
        )
    }

    fn service(add_any: bool) -> String {
        let action = |name: &str, ins: &[&str]| {
            let mut args = String::new();
            for arg in ins {
                write!(
                    args,
                    "<argument><name>{arg}</name><direction>in</direction></argument>"
                )
                .unwrap();
            }
            format!("<action><name>{name}</name><argumentList>{args}</argumentList></action>")
        };
        let mapping = [
            "NewRemoteHost",
            "NewExternalPort",
            "NewProtocol",
            "NewInternalPort",
            "NewInternalClient",
            "NewEnabled",
            "NewPortMappingDescription",
            "NewLeaseDuration",
        ];
        let add_any = if add_any {
            action("AddAnyPortMapping", &mapping)
        } else {
            String::new()
        };
        format!(
            r#"<?xml version="1.0"?><scpd xmlns="urn:schemas-upnp-org:service-1-0"><actionList>{}{}{}{add_any}</actionList></scpd>"#,
            action("AddPortMapping", &mapping),
            action(
                "DeletePortMapping",
                &["NewRemoteHost", "NewExternalPort", "NewProtocol"]
            ),
            action("GetExternalIPAddress", &[]),
        )
    }

    /// Its `NOTIFY` announcement that it is alive, at its description's location.
    pub(crate) fn announcement() -> Vec<u8> {
        Self::announcement_at(DrivenNet::ROUTER)
    }

    /// A router's `NOTIFY` announcement that it is alive, its description at `router`.
    pub(crate) fn announcement_at(router: SocketAddrV4) -> Vec<u8> {
        format!(
            "NOTIFY * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nCACHE-CONTROL: max-age=1800\r\n\
             LOCATION: http://{router}/desc.xml\r\nNT: \
             urn:schemas-upnp-org:device:InternetGatewayDevice:1\r\nNTS: ssdp:alive\r\nUSN: \
             uuid:fake::urn:schemas-upnp-org:device:InternetGatewayDevice:1\r\n\r\n"
        )
        .into_bytes()
    }

    pub(crate) fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }
}
