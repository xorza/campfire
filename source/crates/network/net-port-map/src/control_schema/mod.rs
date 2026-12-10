use crate::xml_element::XmlElement;

/// A WAN connection service's schema: each action it offers, by which a request names its
/// values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ControlSchema(Vec<Action>);

/// An action of the service: its name, and the names of its arguments in, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Action {
    name: String,
    inputs: Vec<String>,
}

impl ControlSchema {
    /// The schema `body` holds: the actions of its first `actionList`, each with a name and an
    /// `argumentList`, as `igd-next` read them; none for a document that does not read or holds
    /// no list.
    pub(crate) fn parse(body: &[u8]) -> Option<Self> {
        let root = XmlElement::parse(body)?;
        let list = root.child("actionList")?;
        let actions = list.children("action").filter_map(|action| {
            let name = action.child_text("name")?.to_owned();
            let arguments = action.child("argumentList")?;
            let inputs = arguments.children("argument").filter_map(Self::input);
            Some(Action {
                name,
                inputs: inputs.collect(),
            })
        });
        Some(Self(actions.collect()))
    }

    /// The name of `argument` when it goes in.
    fn input(argument: &XmlElement) -> Option<String> {
        if argument.child_text("direction")? != "in" {
            return None;
        }
        Some(argument.child_text("name")?.to_owned())
    }

    /// The arguments in of `action`, when the service offers it.
    pub(crate) fn arguments(&self, action: &str) -> Option<&[String]> {
        self.0
            .iter()
            .find(|offered| offered.name == action)
            .map(|offered| offered.inputs.as_slice())
    }
}

#[cfg(test)]
mod tests;
