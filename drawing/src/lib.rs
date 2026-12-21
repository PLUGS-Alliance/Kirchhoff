//! One board as it is drawn: the edits that an agent or a station of the twin can make, and what the proved crates say of
//! the result. The server and the twin both draw through `api`, so a board gets the same checks whoever draws it.

pub mod api;
pub mod design;
pub mod facts;
pub mod kicad;
pub mod schematic;
pub mod tools;
pub mod units;
pub mod view;
