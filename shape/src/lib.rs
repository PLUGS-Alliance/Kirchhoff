//! The shapes of real parts: solids with rounded edges, bent leads, wound wire and printed letters, made from the figures
//! that a part's maker gives on its drawing. The figures are in the catalogue; this crate holds only the methods.
//!
//! `family` makes a part from its figures, `agree` checks that the part sits on the land that a board has for it.

pub mod agree;
pub mod family;
pub mod geom;
pub mod letters;
pub mod mesh;
pub mod solid;
