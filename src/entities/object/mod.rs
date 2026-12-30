//! Self-describing SerDe helpers for maps and simple object values.

pub mod map_ser_de;
pub mod object_ser_de;

pub use map_ser_de::MapSerDe;
pub use object_ser_de::ObjectValue as SerDeObject;
pub use object_ser_de::{ObjectSerDe, ObjectValue};
