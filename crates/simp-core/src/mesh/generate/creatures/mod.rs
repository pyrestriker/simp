//! Animal generators, split into bipeds, quadrupeds and small critters.

mod bipeds;
mod critters;
mod quadrupeds;

pub(super) use bipeds::{biped, biped_alien, biped_man, biped_sasquatch, biped_woman};
pub(super) use critters::{bird, insect, snake, spider};
pub(super) use quadrupeds::{bear, capybara, cat, dog, fox, koala, quadruped};
