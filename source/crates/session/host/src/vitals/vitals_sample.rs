use serde::Serialize;
use serde::de::DeserializeOwned;

/// A sample of an app's vitals, a struct of the sections it runs, which its JSON line and its
/// console's table name by its fields (02-engine-core.md, A section for each layer, composed by the
/// app). Its sampler fills one in place, so a sample's buffers are kept from one to the next.
pub trait VitalsSample:
    Clone + Default + Serialize + DeserializeOwned + Send + Sync + 'static
{
    /// The log's message of its app's samples, which tells a server's from a client's in one log.
    const MESSAGE: &'static str;
}
