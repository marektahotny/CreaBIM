//! Building services calculations: the water supply first, then drainage,
//! heating, gas, ventilation and medical gases, ported from the C# core
//! PilonHydraulika (PilonDesigner) and checked against it number for
//! number (`tests/parity.rs`, the expected values written by
//! `tools/parity`).
//!
//! A network is a tree from its source (the connection, a heater) out to
//! its fixtures: pipes, fittings, accessories and fixtures, each a
//! [`network::Node`]. The calculations size its pipes to the standards
//! (STN EN 806-3, STN 73 6655, DIN 1988-300) and find the pressure it
//! needs at its root.

pub mod airbalance;
pub mod airheater;
pub mod airvalves;
pub mod anchorage;
pub mod basecheck;
pub mod beamcalc;
pub mod bonding;
pub mod calcresults;
pub mod circpump;
pub mod circuits;
pub mod circulation;
pub mod coolingload;
pub mod coolnorm;
pub mod drainacc;
pub mod drainnorm;
pub mod ductinsul;
pub mod ductlosses;
pub mod ductsizing;
pub mod electrical;
pub mod evacuation;
pub mod expansion;
pub mod expvessel;
pub mod extlib;
pub mod extractfans;
pub mod feeder;
pub mod firewater;
pub mod fittings;
pub mod fixtures;
pub mod fixturespec;
pub mod floorcheck;
pub mod floorheat;
pub mod fluid;
pub mod foundation;
pub mod frame2d;
pub mod frame3d;
pub mod gas;
pub mod glaser;
pub mod hangercheck;
pub mod heatdetail;
pub mod heating;
pub mod heatloss;
pub mod herzdp;
pub mod herzvalves;
pub mod hpsizing;
pub mod humidifier;
pub mod hydraulics;
pub mod jointcheck;
pub mod libtables;
pub mod makerzeta;
pub mod medgas;
pub mod model;
pub mod network;
pub mod openwind;
pub mod peak_flow;
pub mod pipe_types;
pub mod pipeinsul;
pub mod psi;
pub mod radiators;
pub mod rcbars;
pub mod rccolumn;
pub mod rclintel;
pub mod rcstair;
pub mod recuperation;
pub mod refrigerant;
pub mod resize;
pub mod roofcheck;
pub mod sanitary;
pub mod servicecalc;
pub mod servicecheck;
pub mod servicepart;
pub mod settings;
mod sizing;
pub mod statics;
pub mod steelcheck;
pub mod steelframe;
pub mod storm;
pub mod thermcheck;
pub mod thermfield;
pub mod timberjoint;
pub mod tree;
pub mod ufhnorm;
pub mod ufhroute;
pub mod water;
pub mod waterdemand;
pub mod waternorm;
pub mod wind;
pub mod zonemap;

pub use fluid::Fluid;
pub use network::{Network, Node, NodeId, NodeKind, PipeSize};
pub use settings::Settings;
pub use water::{run as water, SystemKind, WaterResult};
