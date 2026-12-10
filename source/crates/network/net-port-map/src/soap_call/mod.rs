use crate::error::SoapError;
use crate::xml_element::XmlElement;

/// SOAP 1.1's envelope and encoding namespaces.
const ENVELOPE: &str = "http://schemas.xmlsoap.org/soap/envelope/";
const ENCODING: &str = "http://schemas.xmlsoap.org/soap/encoding/";

/// One action of a UPnP router's WAN connection service, as SOAP over HTTP carries it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SoapCall<'a> {
    pub(crate) service_type: &'a str,
    pub(crate) action: &'a str,
}

impl SoapCall<'_> {
    /// The value of the request's `SOAPAction` header.
    pub(crate) fn header(&self) -> String {
        format!("\"{}#{}\"", self.service_type, self.action)
    }

    /// The request's envelope, the router's service type and each value escaped: each of
    /// `arguments`, in their order, as the router's schema names them, with the value `value`
    /// gives it. An argument with no value is left out, as `igd-next` left out one it did not
    /// know, so only a name `value` knows becomes an element.
    pub(crate) fn envelope(
        &self,
        arguments: &[String],
        value: impl Fn(&str) -> Option<String>,
    ) -> Vec<u8> {
        let mut out = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><s:Envelope xmlns:s="{ENVELOPE}" s:encodingStyle="{ENCODING}"><s:Body><u:{action} xmlns:u=""#,
            action = self.action
        );
        XmlElement::escape(self.service_type, &mut out);
        out.push_str("\">");
        for argument in arguments {
            let Some(value) = value(argument) else {
                continue;
            };
            out.push('<');
            out.push_str(argument);
            out.push('>');
            XmlElement::escape(&value, &mut out);
            out.push_str("</");
            out.push_str(argument);
            out.push('>');
        }
        out.push_str("</u:");
        out.push_str(self.action);
        out.push_str("></s:Body></s:Envelope>");
        out.into_bytes()
    }

    /// The action's response in the reply `body`, or the UPnP error code of its fault.
    pub(crate) fn reply(&self, body: &[u8]) -> Result<XmlElement, SoapError> {
        let mut root = XmlElement::parse(body).ok_or(SoapError::Reply)?;
        let mut reply = root.take_child("Body").ok_or(SoapError::Reply)?;
        if let Some(response) = reply.take_child(&format!("{}Response", self.action)) {
            return Ok(response);
        }
        let code = reply
            .child("Fault")
            .and_then(|fault| fault.child("detail"))
            .and_then(|detail| detail.child("UPnPError"))
            .and_then(|error| error.child_text("errorCode"))
            .and_then(|code| code.trim().parse().ok())
            .ok_or(SoapError::Reply)?;
        Err(SoapError::Refused(code))
    }
}

#[cfg(test)]
mod tests;
