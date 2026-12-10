//! Asks a home router to forward a server's port, on a thread of its own: PCP, then NAT-PMP, at
//! the default gateway, then UPnP-IGD. The decisions are in (11-net-stack/port-map.md).

mod control_schema;
#[cfg(test)]
mod driven_net;
mod epoch;
mod error;
mod gateway;
mod gateway_announcement;
mod map_io;
mod map_times;
mod map_turn;
mod mapping;
mod nat_pmp_map;
mod pcp_map;
mod port_map;
mod port_mapper;
mod reply_error;
mod router_description;
mod router_http;
mod router_url;
mod soap_call;
mod ssdp_announcement;
mod ssdp_headers;
mod ssdp_search;
mod thread_stop;
mod turn_wait;
mod upnp_gateway;
mod xml_element;

pub use crate::port_map::PortMap;
