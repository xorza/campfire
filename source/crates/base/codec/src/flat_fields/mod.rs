use std::fmt::{self, Write};
use std::slice;

use serde::Serialize;
use serde::ser::{
    SerializeMap, SerializeSeq, SerializeStruct, SerializeStructVariant, SerializeTuple,
    SerializeTupleStruct, SerializeTupleVariant, Serializer,
};

use crate::error::FlattenError;

/// A value's leaves, each by the dotted path of the fields, variants, keys and indices that reach
/// it, in the order its type serializes them: what lays a struct of sections out as the rows of a
/// table in the order its code declares them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FlatFields {
    leaves: Vec<FlatField>,
}

/// A leaf of a value: its path, empty for a value that is one leaf, and its text, none for a
/// value that is none or a unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlatField {
    pub path: String,
    pub text: Option<String>,
}

impl FlatFields {
    /// The leaves of `value`; an error when its `Serialize` fails or a map's key is no scalar.
    pub fn of<T: Serialize + ?Sized>(value: &T) -> Result<Self, FlattenError> {
        let mut fields = Self::default();
        value.serialize(Flattener {
            leaves: &mut fields.leaves,
            path: &mut String::new(),
        })?;
        Ok(fields)
    }

    pub fn iter(&self) -> slice::Iter<'_, FlatField> {
        self.leaves.iter()
    }
}

impl<'a> IntoIterator for &'a FlatFields {
    type Item = &'a FlatField;
    type IntoIter = slice::Iter<'a, FlatField>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Writes the leaves of one value at `path`, which it leaves as it found it.
#[derive(Debug)]
struct Flattener<'a> {
    leaves: &'a mut Vec<FlatField>,
    path: &'a mut String,
}

impl<'a> Flattener<'a> {
    /// The leaf of `text` at the path, the whole of a serializer method's work.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "it gives the result of each method of serde's serializer that writes a leaf"
    )]
    fn leaf(self, text: Option<String>) -> Result<(), FlattenError> {
        self.leaves.push(FlatField {
            path: self.path.clone(),
            text,
        });
        Ok(())
    }

    fn text(self, text: &dyn fmt::Display) -> Result<(), FlattenError> {
        self.leaf(Some(text.to_string()))
    }

    /// The compound whose leaves go below this path, after `segment` when it names one.
    fn compound(self, segment: Option<&str>) -> Compound<'a> {
        let end = self.path.len();
        if let Some(segment) = segment {
            Compound::push(self.path, &segment);
        }
        Compound {
            leaves: self.leaves,
            path: self.path,
            end,
            index: 0,
            key: None,
        }
    }
}

/// A struct, a variant, a sequence, a tuple or a map being written: its leaves go below its path,
/// a field by its name, an item by its index from 0, a map's entry by its key's text; at its end
/// the path is cut back to `end`.
#[derive(Debug)]
struct Compound<'a> {
    leaves: &'a mut Vec<FlatField>,
    path: &'a mut String,
    end: usize,
    index: usize,
    key: Option<String>,
}

impl Compound<'_> {
    fn push(path: &mut String, segment: &dyn fmt::Display) {
        if !path.is_empty() {
            path.push('.');
        }
        write!(path, "{segment}").expect("a string writes");
    }

    /// Serializes `value` below the compound's path by `segment`.
    fn below<T: Serialize + ?Sized>(
        &mut self,
        segment: &dyn fmt::Display,
        value: &T,
    ) -> Result<(), FlattenError> {
        let end = self.path.len();
        Self::push(self.path, segment);
        let written = value.serialize(Flattener {
            leaves: &mut *self.leaves,
            path: &mut *self.path,
        });
        self.path.truncate(end);
        written
    }

    fn item<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), FlattenError> {
        let index = self.index;
        self.index += 1;
        self.below(&index, value)
    }

    /// Cuts the path back to the compound's own.
    fn close(self) {
        self.path.truncate(self.end);
    }
}

impl<'a> Serializer for Flattener<'a> {
    type Ok = ();
    type Error = FlattenError;
    type SerializeSeq = Compound<'a>;
    type SerializeTuple = Compound<'a>;
    type SerializeTupleStruct = Compound<'a>;
    type SerializeTupleVariant = Compound<'a>;
    type SerializeMap = Compound<'a>;
    type SerializeStruct = Compound<'a>;
    type SerializeStructVariant = Compound<'a>;

    fn serialize_bool(self, v: bool) -> Result<(), FlattenError> {
        self.text(&v)
    }

    fn serialize_i8(self, v: i8) -> Result<(), FlattenError> {
        self.text(&v)
    }

    fn serialize_i16(self, v: i16) -> Result<(), FlattenError> {
        self.text(&v)
    }

    fn serialize_i32(self, v: i32) -> Result<(), FlattenError> {
        self.text(&v)
    }

    fn serialize_i64(self, v: i64) -> Result<(), FlattenError> {
        self.text(&v)
    }

    fn serialize_i128(self, v: i128) -> Result<(), FlattenError> {
        self.text(&v)
    }

    fn serialize_u8(self, v: u8) -> Result<(), FlattenError> {
        self.text(&v)
    }

    fn serialize_u16(self, v: u16) -> Result<(), FlattenError> {
        self.text(&v)
    }

    fn serialize_u32(self, v: u32) -> Result<(), FlattenError> {
        self.text(&v)
    }

    fn serialize_u64(self, v: u64) -> Result<(), FlattenError> {
        self.text(&v)
    }

    fn serialize_u128(self, v: u128) -> Result<(), FlattenError> {
        self.text(&v)
    }

    fn serialize_f32(self, v: f32) -> Result<(), FlattenError> {
        self.text(&v)
    }

    fn serialize_f64(self, v: f64) -> Result<(), FlattenError> {
        self.text(&v)
    }

    fn serialize_char(self, v: char) -> Result<(), FlattenError> {
        self.text(&v)
    }

    fn serialize_str(self, v: &str) -> Result<(), FlattenError> {
        self.text(&v)
    }

    /// Bytes as their hex digits, two to a byte.
    fn serialize_bytes(self, v: &[u8]) -> Result<(), FlattenError> {
        let mut text = String::with_capacity(v.len() * 2);
        for byte in v {
            write!(text, "{byte:02x}").expect("a string writes");
        }
        self.leaf(Some(text))
    }

    fn serialize_none(self) -> Result<(), FlattenError> {
        self.leaf(None)
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<(), FlattenError> {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<(), FlattenError> {
        self.leaf(None)
    }

    fn serialize_unit_struct(self, _: &'static str) -> Result<(), FlattenError> {
        self.leaf(None)
    }

    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
    ) -> Result<(), FlattenError> {
        self.text(&variant)
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        value: &T,
    ) -> Result<(), FlattenError> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<(), FlattenError> {
        let mut compound = self.compound(None);
        compound.below(&variant, value)?;
        compound.close();
        Ok(())
    }

    fn serialize_seq(self, _: Option<usize>) -> Result<Compound<'a>, FlattenError> {
        Ok(self.compound(None))
    }

    fn serialize_tuple(self, _: usize) -> Result<Compound<'a>, FlattenError> {
        Ok(self.compound(None))
    }

    fn serialize_tuple_struct(
        self,
        _: &'static str,
        _: usize,
    ) -> Result<Compound<'a>, FlattenError> {
        Ok(self.compound(None))
    }

    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Compound<'a>, FlattenError> {
        Ok(self.compound(Some(variant)))
    }

    fn serialize_map(self, _: Option<usize>) -> Result<Compound<'a>, FlattenError> {
        Ok(self.compound(None))
    }

    fn serialize_struct(self, _: &'static str, _: usize) -> Result<Compound<'a>, FlattenError> {
        Ok(self.compound(None))
    }

    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Compound<'a>, FlattenError> {
        Ok(self.compound(Some(variant)))
    }
}

impl SerializeSeq for Compound<'_> {
    type Ok = ();
    type Error = FlattenError;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), FlattenError> {
        self.item(value)
    }

    fn end(self) -> Result<(), FlattenError> {
        self.close();
        Ok(())
    }
}

impl SerializeTuple for Compound<'_> {
    type Ok = ();
    type Error = FlattenError;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), FlattenError> {
        self.item(value)
    }

    fn end(self) -> Result<(), FlattenError> {
        self.close();
        Ok(())
    }
}

impl SerializeTupleStruct for Compound<'_> {
    type Ok = ();
    type Error = FlattenError;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), FlattenError> {
        self.item(value)
    }

    fn end(self) -> Result<(), FlattenError> {
        self.close();
        Ok(())
    }
}

impl SerializeTupleVariant for Compound<'_> {
    type Ok = ();
    type Error = FlattenError;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), FlattenError> {
        self.item(value)
    }

    fn end(self) -> Result<(), FlattenError> {
        self.close();
        Ok(())
    }
}

impl SerializeMap for Compound<'_> {
    type Ok = ();
    type Error = FlattenError;

    /// Takes the key's text, of a key that is one leaf with a text.
    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), FlattenError> {
        let mut leaves = FlatFields::of(key)?.leaves;
        let leaf = leaves.pop().ok_or(FlattenError::KeyNotScalar)?;
        if !leaves.is_empty() || !leaf.path.is_empty() {
            return Err(FlattenError::KeyNotScalar);
        }
        self.key = Some(leaf.text.ok_or(FlattenError::KeyNotScalar)?);
        Ok(())
    }

    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), FlattenError> {
        let key = self
            .key
            .take()
            .expect("serde gives a map's key before its value");
        self.below(&key, value)
    }

    fn end(self) -> Result<(), FlattenError> {
        self.close();
        Ok(())
    }
}

impl SerializeStruct for Compound<'_> {
    type Ok = ();
    type Error = FlattenError;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        name: &'static str,
        value: &T,
    ) -> Result<(), FlattenError> {
        self.below(&name, value)
    }

    fn end(self) -> Result<(), FlattenError> {
        self.close();
        Ok(())
    }
}

impl SerializeStructVariant for Compound<'_> {
    type Ok = ();
    type Error = FlattenError;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        name: &'static str,
        value: &T,
    ) -> Result<(), FlattenError> {
        self.below(&name, value)
    }

    fn end(self) -> Result<(), FlattenError> {
        self.close();
        Ok(())
    }
}

#[cfg(test)]
mod tests;
