//! How the tool moves between cuts.

use serde::{Deserialize, Serialize};

use super::{LEAD_SIZE, Operation, RAMP_FEED, StrategySpec, is_default, is_ninety, ninety, yes};

/// How the tool moves between cuts.
///
/// What each setting does, and why it defaults as it does, is in
/// `docs/decisions/0004-linking-and-entries.md`.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Linking {
    /// Feed for coming up out of a cut.
    #[serde(default = "default_retract_feed")]
    pub retract_feed: f64,
    /// Feed for descending into material.
    #[serde(default = "default_plunge_feed")]
    pub plunge_feed: f64,
    /// Whether passes may be reordered to shorten travel.
    #[serde(default = "yes")]
    pub reorder: bool,
    /// Whether an open pass may be reversed while reordering, where its
    /// operation is asked to cut one way.
    ///
    /// Off by default: reversing such a pass flips climb for conventional, and
    /// that is a cutting decision rather than a travel one. An operation that
    /// cuts both ways reverses one wherever that is nearer, asked or not
    /// ([`Operation::reverses`]).
    #[serde(default)]
    pub allow_reverse: bool,
    /// How far above the material the tool stops rapiding down and feeds, and up to
    /// which it feeds on the way out, in millimetres.
    #[serde(
        default = "default_safe_distance",
        skip_serializing_if = "is_default_safe_distance"
    )]
    pub safe_distance: f64,
    /// The longest link made without lifting clear, in millimetres: the
    /// strategy's own when not given ([`Operation::stay_down`]), zero to always
    /// lift.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stay_down: Option<f64>,
    /// The radius of the vertical arcs each pass is entered and left along, for a
    /// strategy that follows the part ([`Uses::lead_radius`](super::Uses::lead_radius)),
    /// in millimetres: a tenth of the tool's diameter when not given, zero for
    /// none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_radius: Option<f64>,
    /// How steeply a strategy that cuts level by level ramps into material, along
    /// a ramp or down a helix, in degrees from level
    /// ([`Uses::ramp`](super::Uses::ramp)).
    #[serde(
        default = "default_ramp_angle",
        skip_serializing_if = "is_default_ramp_angle"
    )]
    pub ramp_angle: f64,
    /// Feed along a ramp, in mm/min: 60% of the cutting feed when not given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ramp_feed: Option<f64>,
    /// The leads a 2D profile enters and leaves each ring along, in the waste
    /// beside it: a lead-in and a lead-out, on unless turned off. `None` for
    /// none, written `leads = false`.
    #[serde(
        default = "default_leads",
        with = "leads_setting",
        skip_serializing_if = "is_default_leads"
    )]
    pub leads: Option<Leads>,
    /// How high the tool goes between cuts that are not made staying down.
    #[serde(default, skip_serializing_if = "is_default")]
    pub retraction: Retraction,
    /// How a pass is entered where it starts in material, for a strategy that
    /// offers a choice ([`Operation::entry`]): the first it offers when not
    /// given, a helix for all but flat finishing's ramp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry: Option<Entry>,
    /// The diameter of a helical entry's circle, as the tool's centre goes, in
    /// millimetres: the strategy's own when not given
    /// ([`Operation::helix_diameter`]), smaller where there is no room for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helix_diameter: Option<f64>,
    /// The most a helix or a ramp round a ring descends in one lap, and a
    /// slot's ramp there and back along it, in millimetres: the maximum ramp
    /// stepdown. The operation's stepdown when not given, or without one
    /// the tool's diameter, or for a slot a tenth of it
    /// ([`Operation::ramp_stepdown_for`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ramp_stepdown: Option<f64>,
}

/// How high the tool goes between cuts: the retraction policy.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Retraction {
    /// Up only as far as clears the material under the way across, and the safe
    /// distance above it, as the stock stood before the operation; never above
    /// the retract height unless the material is.
    #[default]
    Minimum,
    /// Up to the retract height, or higher where the material under the way
    /// across is.
    Full,
}

/// How a pass that starts in material is entered.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Entry {
    /// Down a helix at the ramp angle: in the waste beside a profile's lead,
    /// or beside where a pocket's first ring starts.
    #[default]
    Helix,
    /// Straight down at the plunge feed, beside a profile's lead.
    Plunge,
    /// Down along the pass itself, in the direction it cuts, at the ramp angle.
    Ramp,
}

impl Entry {
    /// Its name as a job file writes it.
    pub fn name(self) -> &'static str {
        match self {
            Entry::Helix => "helix",
            Entry::Plunge => "plunge",
            Entry::Ramp => "ramp",
        }
    }
}

/// How a profile comes onto a ring and off it, in the waste beside it: a
/// lead-in and a lead-out, the same both ways: down a vertical arc, along a
/// straight, and round a level arc onto the ring, tangent to it; and off it the
/// same, mirrored. Each is a tenth of the tool's diameter when not given.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Leads {
    /// The level arc's radius, in millimetres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<f64>,
    /// How far round the level arc turns, in degrees: its sweep angle.
    #[serde(default = "ninety", skip_serializing_if = "is_ninety")]
    pub sweep: f64,
    /// The straight before the level arc in and after it out, in millimetres:
    /// the linear lead-in distance; zero for none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub straight: Option<f64>,
    /// The vertical arc's radius, in millimetres: the vertical lead-in radius;
    /// zero for none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertical: Option<f64>,
}

impl Default for Leads {
    /// Every size a tenth of the tool, a quarter turn.
    fn default() -> Self {
        Self {
            radius: None,
            sweep: ninety(),
            straight: None,
            vertical: None,
        }
    }
}

/// The default leads, which a profile has unless they are turned off.
fn default_leads() -> Option<Leads> {
    Some(Leads::default())
}

// Serde's `skip_serializing_if` hands the field by reference.
#[allow(clippy::ref_option)]
fn is_default_leads(v: &Option<Leads>) -> bool {
    *v == default_leads()
}

/// A profile's leads as a job file writes them: a table of their sizes, or
/// `false` for none (and `true` for the defaults, though leaving them out says
/// so).
mod leads_setting {
    use serde::de::{self, MapAccess, Visitor};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::Leads;

    // Serde's `with` hands the field by reference.
    #[allow(clippy::ref_option)]
    pub fn serialize<S: Serializer>(leads: &Option<Leads>, s: S) -> Result<S::Ok, S::Error> {
        match leads {
            None => s.serialize_bool(false),
            Some(l) => l.serialize(s),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Leads>, D::Error> {
        struct Setting;
        impl<'de> Visitor<'de> for Setting {
            type Value = Option<Leads>;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a table of lead sizes, or false for none")
            }

            fn visit_bool<E: de::Error>(self, on: bool) -> Result<Self::Value, E> {
                Ok(on.then(Leads::default))
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                Leads::deserialize(de::value::MapAccessDeserializer::new(map)).map(Some)
            }
        }
        d.deserialize_any(Setting)
    }
}

impl Leads {
    /// The leads for a tool `diameter` across, each size its own or a tenth of
    /// the diameter.
    pub(super) fn sizes(&self, diameter: f64) -> LeadSizes {
        let tenth = LEAD_SIZE.of(diameter);
        LeadSizes {
            radius: self.radius.unwrap_or(tenth),
            sweep: self.sweep,
            straight: self.straight.unwrap_or(tenth),
            vertical: self.vertical.unwrap_or(tenth),
        }
    }
}

/// A profile's leads, sized for its tool.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct LeadSizes {
    /// The level arc's radius, in millimetres.
    pub radius: f64,
    /// How far round the level arc turns, in degrees.
    pub sweep: f64,
    /// The straight, in millimetres.
    pub straight: f64,
    /// The vertical arc's radius, in millimetres.
    pub vertical: f64,
}

impl Default for Linking {
    fn default() -> Self {
        Self {
            retract_feed: default_retract_feed(),
            plunge_feed: default_plunge_feed(),
            reorder: true,
            allow_reverse: false,
            safe_distance: default_safe_distance(),
            stay_down: None,
            lead_radius: None,
            ramp_angle: default_ramp_angle(),
            ramp_feed: None,
            leads: default_leads(),
            retraction: Retraction::Minimum,
            entry: None,
            helix_diameter: None,
            ramp_stepdown: None,
        }
    }
}

default_number!(default_safe_distance, is_default_safe_distance = 2.0);

default_number!(default_ramp_angle, is_default_ramp_angle = 2.0);

fn default_retract_feed() -> f64 {
    1500.0
}

fn default_plunge_feed() -> f64 {
    300.0
}

/// [`Operation::slot_ramp_stepdown`]'s rule where the ramp stepdown is left
/// out, in words, as a panel says it beside what it comes to.
pub const SLOT_RAMP_STEPDOWN: &str = "a third of the tool down a slot";

// Each setting as given, or its strategy's default for the tool: the one place
// the defaults are, so the panel says what the run does.
impl Operation {
    /// The feed along a ramp or a helix, in mm/min: as given, or 60% of the
    /// cutting feed.
    pub(super) fn ramp_feed(&self) -> f64 {
        self.linking
            .ramp_feed
            .unwrap_or(RAMP_FEED.of(self.passes.feed))
    }

    /// The longest link it makes without lifting clear, in millimetres, with a
    /// tool `diameter` across: as given, or its strategy's own
    /// ([`Uses::reach`](super::Uses::reach)). Zero, always lifting, for one
    /// that never stays down, and a trace that does not keep the tool down.
    pub(super) fn stay_down(&self, diameter: f64) -> f64 {
        let uses = self.strategy.uses();
        // A trace keeps the tool down only when asked.
        let kept_down = !matches!(
            self.strategy,
            StrategySpec::Trace {
                keep_tool_down: false,
                ..
            }
        );
        if !uses.stay_down || !kept_down {
            return 0.0;
        }
        self.linking
            .stay_down
            .unwrap_or_else(|| uses.reach.of(diameter))
    }

    /// The radius of the vertical arcs each pass is entered and left along, in
    /// millimetres, with a tool `diameter` across: as given, or a tenth of the
    /// tool, for a strategy that has them
    /// ([`Uses::lead_radius`](super::Uses::lead_radius)); zero for one that has
    /// not.
    pub(super) fn lead_radius(&self, diameter: f64) -> f64 {
        if !self.strategy.uses().lead_radius {
            return 0.0;
        }
        self.linking.lead_radius.unwrap_or(LEAD_SIZE.of(diameter))
    }

    /// Its leads, sized for a tool `diameter` across, when they are on and its
    /// strategy has them ([`Uses::leads`](super::Uses::leads)).
    pub(super) fn leads(&self, diameter: f64) -> Option<LeadSizes> {
        self.linking
            .leads
            .filter(|_| self.strategy.uses().leads)
            .map(|l| l.sizes(diameter))
    }

    /// How a pass that starts in material is entered, for a strategy that offers
    /// a choice ([`Uses::entries`](super::Uses::entries)): as given, or the
    /// first it offers, down a helix for all but flat finishing, which ramps
    /// along its ring.
    pub(super) fn entry(&self) -> Option<Entry> {
        let offered = self.strategy.uses().entries;
        offered
            .first()
            .map(|&first| self.linking.entry.unwrap_or(first))
    }

    /// Whether reordering may turn an open pass round, where it is nearer
    /// from its other end: wherever its strategy cuts both ways
    /// ([`StrategySpec::cuts_both_ways`]), since either way round is what it
    /// was asked, and otherwise only where reversing is allowed
    /// ([`Linking::allow_reverse`]). A closed ring is never turned round.
    pub(super) fn reverses(&self) -> bool {
        self.linking.allow_reverse || self.strategy.cuts_both_ways()
    }

    /// The diameter of a helical entry's circle, as the tool's centre goes, in
    /// millimetres, with a tool `diameter` across whose corners are of radius
    /// `corner`: as given, or its strategy's own
    /// ([`Uses::helix`](super::Uses::helix)). Where there is no room for it,
    /// the helix is made smaller, down to [`Operation::least_helix_diameter`].
    pub(super) fn helix_diameter(&self, diameter: f64, corner: f64) -> f64 {
        self.linking
            .helix_diameter
            .unwrap_or_else(|| self.strategy.uses().helix.diameter(diameter, corner))
    }

    /// The smallest a helical entry is made where there is no room for
    /// [`Operation::helix_diameter`]'s, for the same tool.
    pub(super) fn least_helix_diameter(&self, diameter: f64, corner: f64) -> f64 {
        let largest = self.helix_diameter(diameter, corner);
        self.strategy.uses().helix.least(largest, diameter, corner)
    }

    /// The most a helix or a ramp round a ring descends in one lap, in
    /// millimetres, with a tool `diameter` across: as given, or its stepdown, or
    /// the tool's diameter without one. A slot's is the most its ramp falls
    /// there and back along it ([`Operation::ramp_stepdown_for`]); this is it
    /// for a tool whose flutes are no shorter than two diameters.
    pub(super) fn ramp_stepdown(&self, diameter: f64) -> f64 {
        self.ramp_stepdown_for(diameter, 2.0 * diameter)
    }

    /// The most adaptive clearing's slot down an area's middle descends in
    /// one lap, or one way along, in millimetres, with a tool `diameter`
    /// across: the ramp stepdown as given, or a third of the tool's diameter.
    /// The whole tool is in the material, so it never goes by the stepdown,
    /// as a helix does, which would take a whole level in one lap of a long
    /// ring ([decision 0052]). Its rule, in words: [`SLOT_RAMP_STEPDOWN`].
    ///
    /// [decision 0052]: ../../../../docs/decisions/0052-open-an-area-along-its-middle.md
    pub(super) fn slot_ramp_stepdown(&self, diameter: f64) -> f64 {
        self.linking.ramp_stepdown.unwrap_or(diameter / 3.0)
    }

    /// [`Operation::ramp_stepdown`] for a tool `diameter` across whose flutes
    /// are `flute_length` long. A slot's, without a stepdown, is
    /// `Math.min(tool_fluteLength * 0.75; tool_diameter * 0.1)`.
    pub(super) fn ramp_stepdown_for(&self, diameter: f64, flute_length: f64) -> f64 {
        let without = if matches!(self.strategy, StrategySpec::Slot { .. }) {
            (0.75 * flute_length).min(0.1 * diameter)
        } else {
            diameter
        };
        self.linking
            .ramp_stepdown
            .or(self.stepdown())
            .unwrap_or(without)
    }

    /// [`Operation::ramp_stepdown_for`]'s rule where the ramp stepdown is
    /// left out, in words, as a panel says it beside what it comes to.
    pub fn ramp_stepdown_words(&self) -> &'static str {
        match (self.stepdown(), &self.strategy) {
            (Some(_), _) => "the stepdown",
            (None, StrategySpec::Slot { .. }) => {
                "a tenth of the tool, or 0.75 of its flutes if less"
            }
            (None, _) => "the tool's diameter",
        }
    }
}
