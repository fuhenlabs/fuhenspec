// SPDX-License-Identifier: Apache-2.0
//! `RouteTable` and `Route` — static route declarations.

use alloc::{string::String, vec::Vec};
use fuhenspec_derive::Versioned;
use serde::{Deserialize, Serialize};

use super::{NetworkValidationError, parse_cidr, parse_ip, validate_interface_name};

/// A single static route entry (serde sub-contract of [`RouteTable`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Versioned)]
#[versioned(version = 1, api = 0x524F)]
pub struct Route {
    /// Destination: canonical CIDR (an IPv4 documentation-range block or an IPv6 one) or the
    /// literal `default` (at most one default per table).
    pub destination: String,
    /// Next hop IP address, or empty (`""`) for a local / link route.
    pub next_hop: String,
    /// Interface name this route is bound to (a reference to an
    /// `InterfaceSpec::name`; existence is checked by the consumer).
    pub iface: String,
    /// Route metric; lower values are preferred. Ordering (longest-prefix /
    /// metric application) is the consuming stack's job.
    pub metric: u16,
}

/// A named static route table (v1) — declaration only, never execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Versioned)]
#[versioned(version = 1, api = 0x5254)]
pub struct RouteTable {
    /// Table name: non-empty, ≤ 64 chars.
    pub name: String,
    /// Routes of the table: no duplicated full rows, at most one `default`.
    pub routes: Vec<Route>,
}

impl Route {
    /// Validates a single route (syntax and shape only).
    ///
    /// # Errors
    ///
    /// Returns [`NetworkValidationError::Empty`] for an empty destination
    /// or interface, [`NetworkValidationError::InvalidAddress`] /
    /// [`NetworkValidationError::InvalidPrefix`] when the destination is
    /// not `default` and not a parseable canonical CIDR, and
    /// [`NetworkValidationError::InvalidAddress`] when a non-empty next hop
    /// is not a parseable IP.
    pub fn validate(&self) -> Result<(), NetworkValidationError> {
        if self.destination.is_empty() {
            return Err(NetworkValidationError::Empty);
        }
        if self.destination != "default" {
            if self.destination.len() > crate::network::CIDR_MAX_LEN {
                return Err(NetworkValidationError::TooLong);
            }
            parse_cidr(&self.destination)?;
        }
        if !self.next_hop.is_empty() {
            if self.next_hop.len() > crate::network::IPV6_MAX_LEN {
                return Err(NetworkValidationError::TooLong);
            }
            if !parse_ip(&self.next_hop) {
                return Err(NetworkValidationError::InvalidAddress);
            }
        }
        validate_interface_name(&self.iface)
    }
}

impl RouteTable {
    /// Validates the table: name, every route, at most one `default`
    /// destination, and no duplicated full rows.
    ///
    /// # Errors
    ///
    /// Returns [`NetworkValidationError::Empty`] for an empty name,
    /// [`NetworkValidationError::TooLong`] for a name over 64 chars,
    /// [`NetworkValidationError::TooMany`] for more than `MAX_ROUTES`
    /// entries, [`NetworkValidationError::Duplicate`] when more than one
    /// route has `default` as destination or two routes are identical, and
    /// any route error (destination / next hop / interface).
    pub fn validate(&self) -> Result<(), NetworkValidationError> {
        if self.name.is_empty() {
            return Err(NetworkValidationError::Empty);
        }
        if self.name.len() > 64 {
            return Err(NetworkValidationError::TooLong);
        }
        if self.routes.len() > crate::network::MAX_ROUTES {
            return Err(NetworkValidationError::TooMany);
        }
        let mut default_routes = 0u8;
        for (index, route) in self.routes.iter().enumerate() {
            route.validate()?;
            if route.destination == "default" {
                default_routes += 1;
                if default_routes > 1 {
                    return Err(NetworkValidationError::Duplicate);
                }
            }
            for other in self.routes.iter().skip(index + 1) {
                if route == other {
                    return Err(NetworkValidationError::Duplicate);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::{Versioned, VersionedPayload};
    use std::prelude::v1::*;

    fn route(destination: &str) -> Route {
        Route {
            destination: destination.into(),
            next_hop: "192.0.2.254".into(),
            iface: "eth0".into(),
            metric: 100,
        }
    }

    fn table() -> RouteTable {
        RouteTable {
            name: "main".into(),
            routes: vec![route("192.0.2.0/24"), route("default")],
        }
    }

    #[test]
    fn versioned_contracts_v1() {
        assert_eq!(RouteTable::VERSION, 1);
        assert_eq!(Route::VERSION, 1);
        assert_eq!(RouteTable::RANGE, crate::VersionRange::new(1, 1));
        assert!(<RouteTable as VersionedPayload>::validate(1).is_ok());
        assert!(<RouteTable as VersionedPayload>::validate(2).is_err());
    }

    #[test]
    fn valid_table_passes() {
        assert!(table().validate().is_ok());
        let mut t = table();
        t.routes.push(route("2001:db8::/32"));
        assert!(t.validate().is_ok());
    }

    #[test]
    fn destination_rules() {
        let cases = [
            ("192.0.2.0/24", Ok(())),
            ("2001:db8::/32", Ok(())),
            ("default", Ok(())),
            ("", Err(NetworkValidationError::Empty)),
            ("192.0.2.0", Err(NetworkValidationError::InvalidPrefix)),
            ("192.0.2.0/40", Err(NetworkValidationError::InvalidPrefix)),
            ("2001:db8::/129", Err(NetworkValidationError::InvalidPrefix)),
            ("not-a-cidr", Err(NetworkValidationError::InvalidAddress)),
        ];
        for (destination, expected) in cases {
            let mut t = table();
            t.routes = vec![route(destination)];
            assert_eq!(t.validate(), expected, "destination {destination:?}");
        }
    }

    #[test]
    fn next_hop_rules() {
        for (hop, ok) in [
            ("", true), // local / link route
            ("192.0.2.254", true),
            ("2001:db8::1", true),
            ("not-an-ip", false),
            ("192.0.2.1/24", false), // next hop carries no prefix
        ] {
            let mut r = route("default");
            r.next_hop = hop.into();
            assert_eq!(r.validate().is_ok(), ok, "next hop {hop:?}");
        }
    }

    #[test]
    fn oversized_textual_fields_are_rejected() {
        // Defence in depth: the length cap rejects the pathological input
        // before any parsing work happens.
        let mut t = table();
        t.routes = vec![route("default")];
        t.routes[0].destination = "1".repeat(crate::network::CIDR_MAX_LEN + 1);
        assert_eq!(t.validate(), Err(NetworkValidationError::TooLong));

        let mut t = table();
        t.routes = vec![route("default")];
        t.routes[0].next_hop = "1".repeat(crate::network::IPV6_MAX_LEN + 1);
        assert_eq!(t.validate(), Err(NetworkValidationError::TooLong));

        // The longest canonical next hop is exactly at the cap and valid.
        let mut t = table();
        t.routes = vec![route("default")];
        t.routes[0].next_hop = "ffff:ffff:ffff:ffff:ffff:ffff:255.255.255.255".into();
        assert!(t.validate().is_ok());
    }

    #[test]
    fn iface_rules() {
        let mut r = route("default");
        r.iface = String::new();
        assert_eq!(r.validate(), Err(NetworkValidationError::Empty));
        let mut r = route("default");
        r.iface = "eth 0".into();
        assert_eq!(r.validate(), Err(NetworkValidationError::InvalidCharacter));
    }

    #[test]
    fn single_default_and_no_duplicates() {
        let mut t = table();
        t.routes.push(route("default"));
        assert_eq!(t.validate(), Err(NetworkValidationError::Duplicate));

        let mut t = table();
        t.routes = vec![route("10.0.0.0/8"), route("10.0.0.0/8")];
        assert_eq!(t.validate(), Err(NetworkValidationError::Duplicate));

        // Same destination, different metric = multipath, allowed.
        let mut t = table();
        let mut second = route("10.0.0.0/8");
        second.metric = 200;
        t.routes = vec![route("10.0.0.0/8"), second];
        assert!(t.validate().is_ok());
    }

    #[test]
    fn routes_cardinality_cap_bounds_the_duplicate_scan() {
        let mut t = table();
        t.routes = (0..=crate::network::MAX_ROUTES)
            .map(|i| {
                let mut r = route("192.0.2.0/24");
                r.iface = format!("if{i}");
                r
            })
            .collect();
        assert_eq!(t.validate(), Err(NetworkValidationError::TooMany));

        let mut t = table();
        t.routes = (0..crate::network::MAX_ROUTES)
            .map(|i| {
                let mut r = route("192.0.2.0/24");
                r.iface = format!("if{i}");
                r
            })
            .collect();
        assert!(t.validate().is_ok());
    }

    #[test]
    fn table_name_rules() {
        let mut t = table();
        t.name = String::new();
        assert_eq!(t.validate(), Err(NetworkValidationError::Empty));
        let mut t = table();
        t.name = "x".repeat(65);
        assert_eq!(t.validate(), Err(NetworkValidationError::TooLong));
    }

    #[test]
    fn round_trips_over_postcard_and_envelope() {
        let t = table();
        let payload = postcard::to_allocvec(&t).unwrap();
        let (decoded, rest): (RouteTable, &[u8]) = postcard::take_from_bytes(&payload).unwrap();
        assert!(rest.is_empty(), "strict decode must consume everything");
        assert_eq!(decoded, t);

        let envelope = Versioned::<RouteTable>::new(0x5254, 1, payload); // b"RT"
        assert!(envelope.validate().is_ok());
        let bytes = postcard::to_allocvec(&envelope).unwrap();
        let decoded: Versioned<RouteTable> = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(decoded, envelope);
        let inner: RouteTable = postcard::from_bytes(decoded.payload()).unwrap();
        assert_eq!(inner, t);
    }
}
