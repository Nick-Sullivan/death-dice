//! Dice physics for the game server: each throw is simulated once, here, and every phone plays the
//! recorded frames back, so everyone sees the same throw and the same resting dice. No AWS, no async.

pub mod codec;
pub mod shapes;
pub mod sim;

pub use sim::{Aim, ELEV, FAR_MARGIN, HZ, Inputs, Pose, Still, TRAY_D, TRAY_W, Throw, throw_dice};
