//! Random, synthetic HL7® v2 messages for testing an interface without
//! patient data.
//!
//! A [`Generator`] is seeded with a number and an HL7 release, and makes one
//! message at a time, of any [`Kind`]: `ADT^A01`, `ADT^A04`, `ADT^A08`,
//! `ORM^O01`, or `ORU^R01`. Each message is an ordinary [`hl7_core::v2::Message`],
//! so everything `hl7-core` does — paths, validation, rendering — works on it.
//!
//! # Quick start
//!
//! ```
//! use hl7_fake::{Generator, Kind};
//!
//! let mut generator = Generator::new(42, hl7_core::v2::Version::V2_5);
//! let message = generator.message(Kind::OruR01)?;
//!
//! // Marked as test traffic, from a made-up facility.
//! assert_eq!(message.get("MSH-11")?.as_deref(), Some("T"));
//! assert_eq!(message.get("MSH-4")?.as_deref(), Some("SYNTHETIC"));
//! assert_eq!(message.structure_id(), "ORU_R01");
//!
//! // ER7, ready for a file, an MLLP connection, or a parser under test.
//! let er7 = message.to_er7();
//! assert!(er7.starts_with("MSH|^~\\&|HL7-FAKE|SYNTHETIC|"));
//! # Ok::<(), hl7_core::v2::Error>(())
//! ```
//!
//! # Many messages
//!
//! [`Generator::messages`] cycles through a list of kinds for as long as you
//! take from it, so a mixed feed is one expression:
//!
//! ```
//! use hl7_fake::{Generator, Kind};
//!
//! let mut generator = Generator::new(7, hl7_core::v2::Version::V2_5);
//! let feed: Vec<hl7_core::v2::Message> = generator
//!     .messages(&[Kind::AdtA01, Kind::OruR01])
//!     .take(10)
//!     .collect::<Result<_, _>>()?;
//!
//! assert_eq!(feed.len(), 10);
//! assert_eq!(feed[0].structure_id(), "ADT_A01");
//! assert_eq!(feed[1].structure_id(), "ORU_R01");
//! // Control IDs count up across the whole feed.
//! assert_eq!(feed[9].get("MSH-10")?.as_deref(), Some("SYN00000010"));
//! # Ok::<(), hl7_core::v2::Error>(())
//! ```
//!
//! # Reproducing a failure
//!
//! The same seed gives the same messages, so a test that walks many seeds
//! only has to report the seed that failed. Nothing reads the clock, the
//! environment, or the operating system's random source.
//!
//! ```
//! use hl7_fake::{Generator, Kind};
//!
//! fn interface_accepts(message: &hl7_core::v2::Message) -> bool {
//!     // Stand-in for the interface under test.
//!     message.get("PID-3.1").ok().flatten().is_some()
//! }
//!
//! for seed in 0..50 {
//!     let mut generator = Generator::new(seed, hl7_core::v2::Version::V2_5);
//!     for kind in Kind::ALL {
//!         let message = generator.message(kind)?;
//!         assert!(
//!             interface_accepts(&message),
//!             "rejected {kind} #{} from seed {}",
//!             generator.count(),
//!             generator.seed(),
//!         );
//!     }
//! }
//!
//! // Two generators with one seed agree, message for message.
//! let mut first = Generator::new(1234, hl7_core::v2::Version::V2_5);
//! let mut again = Generator::new(1234, hl7_core::v2::Version::V2_5);
//! assert_eq!(
//!     first.message(Kind::AdtA08)?.to_er7(),
//!     again.message(Kind::AdtA08)?.to_er7()
//! );
//! # Ok::<(), hl7_core::v2::Error>(())
//! ```
//!
//! # Every release
//!
//! A generator writes messages for the release it was given, and every
//! kind validates with no error under every release from 2.1 to 2.9:
//!
//! ```
//! use hl7_core::v2::{Severity, Version};
//! use hl7_fake::{Generator, Kind};
//!
//! let mut generator = Generator::new(0, Version::V2_3);
//! let message = generator.message(Kind::OrmO01)?;
//! assert_eq!(message.version(), Version::V2_3);
//! assert!(message.validate().iter().all(|d| d.severity != Severity::Error));
//! # Ok::<(), hl7_core::v2::Error>(())
//! ```
//!
//! # What is made up
//!
//! Every message is marked as test traffic (MSH-11 `T`), sent from
//! `HL7-FAKE` at `SYNTHETIC` to `RECEIVER` at `SYNTHETIC`, with control
//! IDs `SYN00000001`, `SYN00000002`, and so on. Names and addresses come from
//! `fake`'s English word lists, combined at random; medical record numbers
//! belong to an assigning authority called `SYNTHETIC`; telephone numbers are
//! in 555-0100 to 555-0199, the North American range reserved for fiction.
//! No value comes from a record. The crate's `spec/index.md` is normative.
//!
//! This crate has no command line; `hl7 fake`, in the `hl7-cli` crate,
//! is the one built on it. The examples directory has runnable programs:
//! `cargo run -p hl7-fake --example write_a_test_file`.
//!
//! HL7®, and FHIR® are the registered trademarks of Health Level Seven
//! International and their use of these trademarks does not constitute an
//! endorsement by HL7.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(clippy::missing_docs_in_private_items)]

use fake::Fake;
use fake::faker::address::en::{BuildingNumber, CityName, StateAbbr, StreetName, ZipCode};
use fake::faker::name::en::{FirstName, LastName};
use hl7_core::v2::{Builder, Message, Version};
use rand::rngs::ChaCha8Rng;
use rand::seq::IndexedRandom;
use rand::{RngExt, SeedableRng};

/// The message types a [`Generator`] makes: the trigger events whose
/// message structures `hl7-core` bundles, so every generated message groups
/// into its structure rather than reading flat.
///
/// ```
/// use hl7_fake::Kind;
///
/// let kind: Kind = "ORU^R01".parse()?;
/// assert_eq!(kind, Kind::OruR01);
/// assert_eq!(kind.code_and_trigger(), ("ORU", "R01"));
/// assert_eq!(kind.to_string(), "ORU^R01");
/// # Ok::<(), hl7_fake::UnknownKind>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// `ADT^A01`, admit a patient: `MSH EVN PID PV1`.
    AdtA01,
    /// `ADT^A04`, register an outpatient: `MSH EVN PID PV1`, structure
    /// `ADT_A01`.
    AdtA04,
    /// `ADT^A08`, update patient information: `MSH EVN PID PV1`, structure
    /// `ADT_A01`.
    AdtA08,
    /// `ORM^O01`, a new laboratory order: `MSH PID PV1 ORC OBR`, for one
    /// panel.
    OrmO01,
    /// `ORU^R01`, laboratory results: `MSH PID PV1 OBR` and one numeric `OBX`
    /// per analyte of one panel.
    OruR01,
}

impl Kind {
    /// Every kind, in the order the documentation lists them.
    ///
    /// ```
    /// use hl7_fake::{Generator, Kind};
    ///
    /// // One of each.
    /// let mut generator = Generator::new(0, hl7_core::v2::Version::V2_5);
    /// for kind in Kind::ALL {
    ///     assert_eq!(generator.message(kind)?.get("MSH-9.1")?.as_deref(),
    ///                Some(kind.code_and_trigger().0));
    /// }
    /// # Ok::<(), hl7_core::v2::Error>(())
    /// ```
    pub const ALL: [Kind; 5] = [
        Kind::AdtA01,
        Kind::AdtA04,
        Kind::AdtA08,
        Kind::OrmO01,
        Kind::OruR01,
    ];

    /// MSH-9's message code and trigger event, e.g. `("ADT", "A01")`.
    ///
    /// ```
    /// assert_eq!(hl7_fake::Kind::AdtA04.code_and_trigger(), ("ADT", "A04"));
    /// ```
    #[must_use]
    pub fn code_and_trigger(self) -> (&'static str, &'static str) {
        match self {
            Kind::AdtA01 => ("ADT", "A01"),
            Kind::AdtA04 => ("ADT", "A04"),
            Kind::AdtA08 => ("ADT", "A08"),
            Kind::OrmO01 => ("ORM", "O01"),
            Kind::OruR01 => ("ORU", "R01"),
        }
    }

    /// The message type as HL7 writes it in MSH-9, e.g. `ADT^A01`. This is
    /// also what [`Display`](std::fmt::Display) prints and what
    /// [`FromStr`](std::str::FromStr) reads.
    ///
    /// ```
    /// assert_eq!(hl7_fake::Kind::OrmO01.name(), "ORM^O01");
    /// ```
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Kind::AdtA01 => "ADT^A01",
            Kind::AdtA04 => "ADT^A04",
            Kind::AdtA08 => "ADT^A08",
            Kind::OrmO01 => "ORM^O01",
            Kind::OruR01 => "ORU^R01",
        }
    }
}

impl std::fmt::Display for Kind {
    /// The message type as HL7 writes it, e.g. `ADT^A01`.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.name())
    }
}

/// The error for text that names no [`Kind`]; it carries the text as given.
///
/// ```
/// let error = "ADT^A99".parse::<hl7_fake::Kind>().unwrap_err();
/// assert_eq!(error.0, "ADT^A99");
/// assert!(error.to_string().contains("expected one of ADT^A01"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownKind(pub String);

impl std::fmt::Display for UnknownKind {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "unknown message type {:?}; expected one of ADT^A01, ADT^A04, ADT^A08, ORM^O01, ORU^R01",
            self.0
        )
    }
}

impl std::error::Error for UnknownKind {}

impl std::str::FromStr for Kind {
    type Err = UnknownKind;

    /// `ADT^A01`, or with an underscore for the caret (`ADT_A01`) for shells
    /// where `^` is special; case is ignored.
    ///
    /// ```
    /// use hl7_fake::Kind;
    ///
    /// assert_eq!("ADT^A08".parse::<Kind>()?, Kind::AdtA08);
    /// assert_eq!("adt_a08".parse::<Kind>()?, Kind::AdtA08);
    /// assert!("ADT".parse::<Kind>().is_err());
    /// # Ok::<(), hl7_fake::UnknownKind>(())
    /// ```
    fn from_str(text: &str) -> Result<Kind, UnknownKind> {
        // One canonical spelling to compare against: upper case, caret.
        let wanted = text.to_ascii_uppercase().replace('_', "^");
        Kind::ALL
            .into_iter()
            .find(|kind| kind.name() == wanted)
            .ok_or_else(|| UnknownKind(text.to_string()))
    }
}

/// Makes synthetic messages, one at a time, from a seed.
///
/// Every value in every message is drawn from one ChaCha8 generator seeded
/// with the seed, in a fixed order, so the sequence of messages is fixed by
/// the seed, the release, and the kinds asked for. Each call to
/// [`Generator::message`] numbers its message — the first is 1 — and the
/// number is in the control ID (`SYN00000001`, MSH-10).
///
/// ```
/// use hl7_fake::{Generator, Kind};
///
/// let mut generator = Generator::new(42, hl7_core::v2::Version::V2_5);
/// let admit = generator.message(Kind::AdtA01)?;
/// let result = generator.message(Kind::OruR01)?;
///
/// assert_eq!(admit.get("MSH-10")?.as_deref(), Some("SYN00000001"));
/// assert_eq!(result.get("MSH-10")?.as_deref(), Some("SYN00000002"));
/// assert_eq!(generator.count(), 2);
/// # Ok::<(), hl7_core::v2::Error>(())
/// ```
#[derive(Debug)]
pub struct Generator {
    /// The one source of every value; see the type's documentation.
    rng: ChaCha8Rng,
    /// What `new` was given, kept for reporting.
    seed: u64,
    /// The release every message declares in MSH-12 and is built for.
    version: Version,
    /// How many messages have been made: the last control ID's number.
    number: u64,
}

impl Generator {
    /// A generator for messages of release `version`, seeded with `seed`.
    ///
    /// Any `u64` is a good seed; nearby seeds give unrelated messages.
    ///
    /// ```
    /// let generator = hl7_fake::Generator::new(0, hl7_core::v2::Version::V2_5_1);
    /// assert_eq!(generator.count(), 0);
    /// ```
    #[must_use]
    pub fn new(seed: u64, version: Version) -> Generator {
        Generator {
            rng: ChaCha8Rng::seed_from_u64(seed),
            seed,
            version,
            number: 0,
        }
    }

    /// The seed this generator was made with — what to print when a test
    /// fails, so the run can be repeated.
    ///
    /// ```
    /// assert_eq!(hl7_fake::Generator::new(99, hl7_core::v2::Version::V2_5).seed(), 99);
    /// ```
    #[must_use]
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// The release this generator writes messages for.
    ///
    /// ```
    /// use hl7_core::v2::Version;
    /// assert_eq!(hl7_fake::Generator::new(0, Version::V2_4).version(), Version::V2_4);
    /// ```
    #[must_use]
    pub fn version(&self) -> Version {
        self.version
    }

    /// How many messages this generator has made, which is also the number
    /// in the last one's control ID.
    ///
    /// ```
    /// use hl7_fake::{Generator, Kind};
    ///
    /// let mut generator = Generator::new(0, hl7_core::v2::Version::V2_5);
    /// generator.message(Kind::AdtA01)?;
    /// assert_eq!(generator.count(), 1);
    /// # Ok::<(), hl7_core::v2::Error>(())
    /// ```
    #[must_use]
    pub fn count(&self) -> u64 {
        self.number
    }

    /// The next message, of type `kind`.
    ///
    /// ```
    /// use hl7_fake::{Generator, Kind};
    ///
    /// let mut generator = Generator::new(5, hl7_core::v2::Version::V2_5);
    /// let order = generator.message(Kind::OrmO01)?;
    /// assert_eq!(order.get("ORC-1")?.as_deref(), Some("NW"));       // a new order
    /// assert_eq!(order.get("OBR-4.3")?.as_deref(), Some("LN"));      // coded in LOINC
    /// # Ok::<(), hl7_core::v2::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// The error [`Builder::new`] or [`Builder::build`] reports. Neither
    /// happens for a bundled release, which this crate's tests check for
    /// every kind; it is reported rather than a panic all the same.
    pub fn message(&mut self, kind: Kind) -> Result<Message, hl7_core::v2::Error> {
        // Spec §3: numbering stops at u64::MAX.
        if let Some(next) = self.number.checked_add(1) {
            self.number = next;
        }
        message(kind, self.version, self.number, &mut self.rng)
    }

    /// An endless iterator of messages, taking `kinds` in turn: the first
    /// message is `kinds[0]`, the next `kinds[1]`, and so on, starting over
    /// after the last. Take as many as you need. An empty `kinds` yields
    /// nothing.
    ///
    /// ```
    /// use hl7_fake::{Generator, Kind};
    ///
    /// let mut generator = Generator::new(3, hl7_core::v2::Version::V2_5);
    /// let mut structures = Vec::new();
    /// for message in generator.messages(&[Kind::OrmO01, Kind::OruR01]).take(4) {
    ///     structures.push(message?.structure_id().to_string());
    /// }
    /// assert_eq!(structures, ["ORM_O01", "ORU_R01", "ORM_O01", "ORU_R01"]);
    /// assert_eq!(generator.count(), 4);
    /// # Ok::<(), hl7_core::v2::Error>(())
    /// ```
    pub fn messages<'a>(
        &'a mut self,
        kinds: &'a [Kind],
    ) -> impl Iterator<Item = Result<Message, hl7_core::v2::Error>> + 'a {
        kinds.iter().cycle().map(move |&kind| self.message(kind))
    }
}

/// One numeric observation a panel reports.
struct Analyte {
    /// The observation's LOINC code, for OBX-3.1.
    loinc: &'static str,
    /// Its display name, for OBX-3.2.
    name: &'static str,
    /// UCUM-style units, for OBX-6.1.
    units: &'static str,
    /// Values are in tenths when true, whole numbers otherwise.
    tenths: bool,
    /// The reference range, low and high, for OBX-7; a value outside it is
    /// flagged `L` or `H` in OBX-8.
    reference: (u32, u32),
    /// The wider range values are drawn from, so some results fall outside
    /// the reference range and are flagged.
    drawn: (u32, u32),
}

/// A laboratory panel: what an `ORM^O01` orders and an `ORU^R01` reports.
struct Panel {
    /// The panel's LOINC code, for OBR-4.1.
    loinc: &'static str,
    /// Its display name, for OBR-4.2.
    name: &'static str,
    /// What an `ORU^R01` reports for it, one `OBX` each, in this order.
    analytes: &'static [Analyte],
}

/// The panels, with their LOINC codes. Ranges are typical adult ones,
/// for realistic-looking test data, not clinical reference.
const PANELS: &[Panel] = &[
    Panel {
        loinc: "24331-1",
        name: "Lipid panel",
        analytes: &[
            Analyte {
                loinc: "2093-3",
                name: "Cholesterol",
                units: "mg/dL",
                tenths: false,
                reference: (100, 199),
                drawn: (120, 280),
            },
            Analyte {
                loinc: "2085-9",
                name: "HDL Cholesterol",
                units: "mg/dL",
                tenths: false,
                reference: (40, 90),
                drawn: (25, 100),
            },
            Analyte {
                loinc: "13457-7",
                name: "LDL Cholesterol (calculated)",
                units: "mg/dL",
                tenths: false,
                reference: (0, 99),
                drawn: (50, 200),
            },
            Analyte {
                loinc: "2571-8",
                name: "Triglyceride",
                units: "mg/dL",
                tenths: false,
                reference: (0, 149),
                drawn: (40, 400),
            },
        ],
    },
    Panel {
        loinc: "51990-0",
        name: "Basic metabolic panel",
        analytes: &[
            Analyte {
                loinc: "2345-7",
                name: "Glucose",
                units: "mg/dL",
                tenths: false,
                reference: (70, 99),
                drawn: (60, 200),
            },
            Analyte {
                loinc: "2951-2",
                name: "Sodium",
                units: "mmol/L",
                tenths: false,
                reference: (136, 145),
                drawn: (128, 150),
            },
            Analyte {
                loinc: "2823-3",
                name: "Potassium",
                units: "mmol/L",
                tenths: true,
                reference: (35, 51),
                drawn: (30, 60),
            },
            Analyte {
                loinc: "2075-0",
                name: "Chloride",
                units: "mmol/L",
                tenths: false,
                reference: (98, 107),
                drawn: (92, 112),
            },
            Analyte {
                loinc: "3094-0",
                name: "Urea nitrogen",
                units: "mg/dL",
                tenths: false,
                reference: (7, 20),
                drawn: (4, 40),
            },
            Analyte {
                loinc: "2160-0",
                name: "Creatinine",
                units: "mg/dL",
                tenths: true,
                reference: (6, 13),
                drawn: (4, 30),
            },
        ],
    },
    Panel {
        loinc: "58410-2",
        name: "Complete blood count",
        analytes: &[
            Analyte {
                loinc: "6690-2",
                name: "Leukocytes",
                units: "10*3/uL",
                tenths: true,
                reference: (45, 110),
                drawn: (25, 180),
            },
            Analyte {
                loinc: "718-7",
                name: "Hemoglobin",
                units: "g/dL",
                tenths: true,
                reference: (120, 175),
                drawn: (90, 190),
            },
            Analyte {
                loinc: "4544-3",
                name: "Hematocrit",
                units: "%",
                tenths: false,
                reference: (36, 52),
                drawn: (28, 58),
            },
            Analyte {
                loinc: "777-3",
                name: "Platelets",
                units: "10*3/uL",
                tenths: false,
                reference: (150, 400),
                drawn: (90, 520),
            },
        ],
    },
];

/// The `number`th generated message, of type `kind`, for `version`.
fn message(
    kind: Kind,
    version: Version,
    number: u64,
    rng: &mut ChaCha8Rng,
) -> Result<Message, hl7_core::v2::Error> {
    let (code, trigger) = kind.code_and_trigger();
    // Results are observed no later than the message reporting them is
    // sent (spec §5). The times are fixed width, so text order is time order.
    let mut sent = timestamp(rng);
    let mut observed = String::new();
    if kind == Kind::OruR01 {
        let mut times = [sent, timestamp(rng)];
        times.sort();
        [observed, sent] = times;
    }
    let builder = Builder::new(version)?
        .message_type(code, trigger)
        .control_id(&format!("SYN{number:08}"))
        .timestamp(&sent)
        .sending("HL7-FAKE", "SYNTHETIC")
        .receiving("RECEIVER", "SYNTHETIC")
        .processing_id("T");
    let builder = match kind {
        Kind::AdtA01 | Kind::AdtA04 | Kind::AdtA08 => {
            let builder = builder
                .segment("EVN")
                .set("EVN-1", trigger)
                .set("EVN-2", &sent);
            visit(patient(builder, rng), rng)
        }
        Kind::OrmO01 => {
            let panel = PANELS.choose(rng).unwrap_or(&LIPID_FALLBACK);
            let placer = format!("ORD{number:08}");
            visit(patient(builder, rng), rng)
                .segment("ORC")
                .set("ORC-1", "NW")
                .set("ORC-2.1", &placer)
                .set("ORC-9", &sent)
                .segment("OBR")
                .set("OBR-1", "1")
                .set("OBR-2.1", &placer)
                .set("OBR-4.1", panel.loinc)
                .set("OBR-4.2", panel.name)
                .set("OBR-4.3", "LN")
        }
        Kind::OruR01 => {
            let panel = PANELS.choose(rng).unwrap_or(&LIPID_FALLBACK);
            let mut builder = visit(patient(builder, rng), rng)
                .segment("OBR")
                .set("OBR-1", "1")
                .set("OBR-2.1", &format!("ORD{number:08}"))
                .set("OBR-4.1", panel.loinc)
                .set("OBR-4.2", panel.name)
                .set("OBR-4.3", "LN")
                .set("OBR-7", &observed)
                .set("OBR-25", "F");
            for (index, analyte) in (1_u32..).zip(panel.analytes) {
                let value = rng.random_range(analyte.drawn.0..=analyte.drawn.1);
                let flag = if value < analyte.reference.0 {
                    "L"
                } else if value > analyte.reference.1 {
                    "H"
                } else {
                    "N"
                };
                let range = format!(
                    "{}-{}",
                    decimal(analyte.reference.0, analyte.tenths),
                    decimal(analyte.reference.1, analyte.tenths)
                );
                builder = builder
                    .segment("OBX")
                    .set("OBX-1", &index.to_string())
                    .set("OBX-2", "NM")
                    .set("OBX-3.1", analyte.loinc)
                    .set("OBX-3.2", analyte.name)
                    .set("OBX-3.3", "LN")
                    .set("OBX-5", &decimal(value, analyte.tenths))
                    .set("OBX-6.1", analyte.units)
                    .set("OBX-7", &range)
                    .set("OBX-8", flag)
                    .set("OBX-11", "F")
                    .set("OBX-14", &observed);
            }
            builder
        }
    };
    builder.build()
}

/// Never chosen: `PANELS` is not empty, but `choose` returns an `Option`.
const LIPID_FALLBACK: Panel = Panel {
    loinc: "24331-1",
    name: "Lipid panel",
    analytes: &[],
};

/// Append a PID for a made-up patient.
fn patient(builder: Builder, rng: &mut ChaCha8Rng) -> Builder {
    let family: String = LastName().fake_with_rng(rng);
    let given: String = FirstName().fake_with_rng(rng);
    let street = format!(
        "{} {}",
        BuildingNumber().fake_with_rng::<String, _>(rng),
        StreetName().fake_with_rng::<String, _>(rng)
    );
    let city: String = CityName().fake_with_rng(rng);
    let state: String = StateAbbr().fake_with_rng(rng);
    // `fake` drops the leading zeros of a low ZIP code.
    let zip: String = ZipCode().fake_with_rng(rng);
    let zip = format!("{zip:0>5}");
    let birth = format!(
        "{:04}{:02}{:02}",
        rng.random_range(1930..=2020_u32),
        rng.random_range(1..=12_u32),
        rng.random_range(1..=28_u32)
    );
    let record = rng.random_range(100_000_000..=999_999_999_u32).to_string();
    let sex = ["F", "M", "U"].choose(rng).copied().unwrap_or("U");
    let phone = format!("(555)555-01{:02}", rng.random_range(0..=99_u32));
    builder
        .segment("PID")
        .set("PID-1", "1")
        .set("PID-3.1", &record)
        .set("PID-3.4", "SYNTHETIC")
        .set("PID-3.5", "MR")
        .set("PID-5.1", &family)
        .set("PID-5.2", &given)
        .set("PID-7", &birth)
        .set("PID-8", sex)
        .set("PID-11.1", &street)
        .set("PID-11.3", &city)
        .set("PID-11.4", &state)
        .set("PID-11.5", &zip)
        .set("PID-13.1", &phone)
}

/// Append a PV1 for a made-up visit.
fn visit(builder: Builder, rng: &mut ChaCha8Rng) -> Builder {
    let class = ["I", "O", "E"].choose(rng).copied().unwrap_or("O");
    let ward = ["MED", "SURG", "ICU", "ER", "CLINIC"]
        .choose(rng)
        .copied()
        .unwrap_or("MED");
    builder
        .segment("PV1")
        .set("PV1-1", "1")
        .set("PV1-2", class)
        .set("PV1-3.1", ward)
        .set("PV1-3.2", &rng.random_range(100..=499_u32).to_string())
        .set("PV1-3.3", &rng.random_range(1..=4_u32).to_string())
}

/// A message time in 2026, as `YYYYMMDDHHMMSS`.
fn timestamp(rng: &mut ChaCha8Rng) -> String {
    format!(
        "2026{:02}{:02}{:02}{:02}{:02}",
        rng.random_range(1..=12_u32),
        rng.random_range(1..=28_u32),
        rng.random_range(0..=23_u32),
        rng.random_range(0..=59_u32),
        rng.random_range(0..=59_u32)
    )
}

/// `value` as text: itself, or read as tenths with one decimal place.
fn decimal(value: u32, tenths: bool) -> String {
    if !tenths {
        return value.to_string();
    }
    let whole = value.checked_div(10).unwrap_or(0);
    let fraction = value.checked_rem(10).unwrap_or(0);
    format!("{whole}.{fraction}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbering_stops_at_the_largest_number() {
        let mut generator = Generator::new(0, Version::V2_5);
        generator.number = u64::MAX;
        let message = generator.message(Kind::AdtA01).unwrap();
        assert_eq!(generator.count(), u64::MAX);
        assert_eq!(
            message.get("MSH-10").unwrap().unwrap(),
            "SYN18446744073709551615"
        );
    }

    #[test]
    fn decimals_read_tenths() {
        assert_eq!(decimal(35, true), "3.5");
        assert_eq!(decimal(130, true), "13.0");
        assert_eq!(decimal(187, false), "187");
    }
}
