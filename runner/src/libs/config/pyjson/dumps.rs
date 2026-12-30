// This code is part of qrace
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! A serializer that writes as `json.dumps` does, floats that are not finite included

use std::fmt::Write;

use serde::ser::{self, Serialize};
use serde_json::Error;

use super::{Style, float_repr};

/// Writes one value onto the text
// `'a`: it writes into a string borrowed from its caller, as each value within does in turn
pub(super) struct Dumps<'a> {
    pub(super) text: &'a mut String,
}

impl Dumps<'_> {
    /// Writes a value that holds no other
    fn write_leaf<T: Serialize + ?Sized>(self, value: &T) -> Result<(), Error> {
        self.text.push_str(&super::write_json(value, Style::Dumps)?);
        Ok(())
    }

    /// Writes a float, one that is not finite by its JavaScript name
    fn write_float(self, value: f64) {
        if value.is_nan() {
            self.text.push_str("NaN");
        } else if value.is_infinite() {
            self.text
                .push_str(if value > 0.0 { "Infinity" } else { "-Infinity" });
        } else {
            self.text.push_str(&float_repr(value));
        }
    }
}

/// An array or an object being written, closed by `close`
pub(super) struct Compound<'a> {
    text: &'a mut String,
    is_first: bool,
    close: &'static str,
}

impl<'a> Compound<'a> {
    /// Starts an array or an object
    fn open(text: &'a mut String, open: &str, close: &'static str) -> Self {
        text.push_str(open);
        Self {
            text,
            is_first: true,
            close,
        }
    }

    /// Writes the comma before every entry but the first
    fn separate(&mut self) {
        if !self.is_first {
            self.text.push_str(", ");
        }
        self.is_first = false;
    }

    /// Writes an entry of an array
    fn write_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.separate();
        value.serialize(Dumps { text: self.text })
    }

    /// A key is written as a string, as `json.dumps` writes a number that is a key
    fn write_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Error> {
        self.separate();
        let written = super::write_json(key, Style::Dumps)?;
        if written.starts_with('"') {
            self.text.push_str(&written);
        } else {
            let _ = write!(self.text, "\"{written}\"");
        }
        Ok(())
    }

    /// Writes the value of an object's entry, after its key
    fn write_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.text.push_str(": ");
        value.serialize(Dumps { text: self.text })
    }

    /// Writes an entry of an object
    fn write_field<T: Serialize + ?Sized>(&mut self, name: &str, value: &T) -> Result<(), Error> {
        self.write_key(name)?;
        self.write_value(value)
    }

    /// Ends the array or the object
    fn close_text(self) -> Result<(), Error> {
        self.text.push_str(self.close);
        Ok(())
    }
}

/// The serializer's methods for the values that hold no other
macro_rules! leaves {
    ($($method:ident: $type:ty),*) => {$(
        fn $method(self, value: $type) -> Result<(), Error> {
            self.write_leaf(&value)
        }
    )*};
}

impl<'a> ser::Serializer for Dumps<'a> {
    type Ok = ();
    type Error = Error;
    type SerializeSeq = Compound<'a>;
    type SerializeTuple = Compound<'a>;
    type SerializeTupleStruct = Compound<'a>;
    type SerializeTupleVariant = Compound<'a>;
    type SerializeMap = Compound<'a>;
    type SerializeStruct = Compound<'a>;
    type SerializeStructVariant = Compound<'a>;

    leaves!(
        serialize_bool: bool, serialize_i8: i8, serialize_i16: i16, serialize_i32: i32,
        serialize_i64: i64, serialize_i128: i128, serialize_u8: u8, serialize_u16: u16,
        serialize_u32: u32, serialize_u64: u64, serialize_u128: u128, serialize_char: char
    );

    fn serialize_f32(self, value: f32) -> Result<(), Error> {
        self.write_float(f64::from(value));
        Ok(())
    }

    fn serialize_f64(self, value: f64) -> Result<(), Error> {
        self.write_float(value);
        Ok(())
    }

    fn serialize_str(self, value: &str) -> Result<(), Error> {
        self.write_leaf(value)
    }

    fn serialize_bytes(self, value: &[u8]) -> Result<(), Error> {
        self.write_leaf(value)
    }

    fn serialize_none(self) -> Result<(), Error> {
        self.write_leaf(&())
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<(), Error> {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<(), Error> {
        self.write_leaf(&())
    }

    fn serialize_unit_struct(self, _name: &'static str) -> Result<(), Error> {
        self.write_leaf(&())
    }

    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
    ) -> Result<(), Error> {
        self.write_leaf(variant)
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<(), Error> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<(), Error> {
        let mut object = Compound::open(self.text, "{", "}");
        object.write_field(variant, value)?;
        object.close_text()
    }

    fn serialize_seq(self, _length: Option<usize>) -> Result<Compound<'a>, Error> {
        Ok(Compound::open(self.text, "[", "]"))
    }

    fn serialize_tuple(self, _length: usize) -> Result<Compound<'a>, Error> {
        Ok(Compound::open(self.text, "[", "]"))
    }

    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        _length: usize,
    ) -> Result<Compound<'a>, Error> {
        Ok(Compound::open(self.text, "[", "]"))
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        _length: usize,
    ) -> Result<Compound<'a>, Error> {
        self.text.push('{');
        Dumps {
            text: &mut *self.text,
        }
        .write_leaf(variant)?;
        self.text.push_str(": ");
        Ok(Compound::open(self.text, "[", "]}"))
    }

    fn serialize_map(self, _length: Option<usize>) -> Result<Compound<'a>, Error> {
        Ok(Compound::open(self.text, "{", "}"))
    }

    fn serialize_struct(self, _name: &'static str, _length: usize) -> Result<Compound<'a>, Error> {
        Ok(Compound::open(self.text, "{", "}"))
    }

    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        _length: usize,
    ) -> Result<Compound<'a>, Error> {
        self.text.push('{');
        Dumps {
            text: &mut *self.text,
        }
        .write_leaf(variant)?;
        self.text.push_str(": ");
        Ok(Compound::open(self.text, "{", "}}"))
    }
}

impl ser::SerializeSeq for Compound<'_> {
    type Ok = ();
    type Error = Error;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.write_element(value)
    }

    fn end(self) -> Result<(), Error> {
        self.close_text()
    }
}

impl ser::SerializeTuple for Compound<'_> {
    type Ok = ();
    type Error = Error;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.write_element(value)
    }

    fn end(self) -> Result<(), Error> {
        self.close_text()
    }
}

impl ser::SerializeTupleStruct for Compound<'_> {
    type Ok = ();
    type Error = Error;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.write_element(value)
    }

    fn end(self) -> Result<(), Error> {
        self.close_text()
    }
}

impl ser::SerializeTupleVariant for Compound<'_> {
    type Ok = ();
    type Error = Error;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.write_element(value)
    }

    fn end(self) -> Result<(), Error> {
        self.close_text()
    }
}

impl ser::SerializeMap for Compound<'_> {
    type Ok = ();
    type Error = Error;

    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Error> {
        self.write_key(key)
    }

    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.write_value(value)
    }

    fn end(self) -> Result<(), Error> {
        self.close_text()
    }
}

impl ser::SerializeStruct for Compound<'_> {
    type Ok = ();
    type Error = Error;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        name: &'static str,
        value: &T,
    ) -> Result<(), Error> {
        self.write_field(name, value)
    }

    fn end(self) -> Result<(), Error> {
        self.close_text()
    }
}

impl ser::SerializeStructVariant for Compound<'_> {
    type Ok = ();
    type Error = Error;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        name: &'static str,
        value: &T,
    ) -> Result<(), Error> {
        self.write_field(name, value)
    }

    fn end(self) -> Result<(), Error> {
        self.close_text()
    }
}
