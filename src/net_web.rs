//! Browser build: join-code games go through the online server. LAN UDP is desktop-only.
use crate::core::Flow;
use bevy::prelude::*;

pub const DEFAULT_PORT: u16 = 5924;

#[derive(Message, Clone, Debug)]
#[allow(dead_code)]
pub enum NetCmd {
    Host { port: u16, host_era: crate::sim::Era },
    Join { address: String },
    Disconnect,
}

#[derive(Resource, Clone, Debug, Default, PartialEq)]
#[allow(dead_code)]
pub enum NetStatus {
    #[default]
    Offline,
    Hosting { port: u16, lan_ip: String },
    Room { code: String },
    Connecting,
    Connected,
    Failed(String),
}

/// The direct connection's systems. The web build has none; online.rs still runs after this set.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct NetSet;

pub fn plugin(app: &mut App) {
    app.add_message::<NetCmd>().init_resource::<NetStatus>().add_systems(Update, refuse.in_set(Flow::Net).in_set(NetSet));
}

fn refuse(mut cmds: MessageReader<NetCmd>, mut status: ResMut<NetStatus>) {
    for c in cmds.read() {
        *status = match c {
            NetCmd::Disconnect => NetStatus::Offline,
            NetCmd::Host { .. } | NetCmd::Join { .. } => {
                NetStatus::Failed("Same-network games need the desktop or phone app. Use a join code in the browser.".into())
            }
        };
    }
}
