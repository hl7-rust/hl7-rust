//! The segment names HL7® v2 itself defines (spec §4.1).

/// Every segment name defined by any release from 2.1 to 2.9, sorted so that it
/// can be searched. Names only; spec §4.1 says where the list came from.
#[rustfmt::skip]
const STANDARD: [&str; 197] = [
    "ABS", "ACC", "ADD", "ADJ", "AFF", "AIG", "AIL", "AIP", "AIS", "AL1", "APR", "ARQ",
    "ARV", "AUT", "BHS", "BLC", "BLG", "BPO", "BPX", "BTS", "BTX", "BUI", "CDM", "CDO",
    "CER", "CM0", "CM1", "CM2", "CNS", "CON", "CSP", "CSR", "CSS", "CTD", "CTI", "CTR",
    "DB1", "DEV", "DG1", "DMI", "DON", "DPS", "DRG", "DSC", "DSP", "DST", "ECD", "ECR",
    "EDU", "EQL", "EQP", "EQU", "ERQ", "ERR", "EVN", "FAC", "FHS", "FT1", "FTS", "GOL",
    "GP1", "GP2", "GT1", "IAM", "IAR", "IIM", "ILT", "IN1", "IN2", "IN3", "INV", "IPC",
    "IPR", "ISD", "ITM", "IVC", "IVT", "LAN", "LCC", "LCH", "LDP", "LOC", "LRL", "MCP",
    "MFA", "MFE", "MFI", "MRG", "MSA", "MSH", "NCK", "NDS", "NK1", "NPU", "NSC", "NST",
    "NTE", "OBR", "OBX", "ODS", "ODT", "OH1", "OH2", "OH3", "OH4", "OM1", "OM2", "OM3",
    "OM4", "OM5", "OM6", "OM7", "OMC", "ORC", "ORG", "ORO", "OVR", "PAC", "PCE", "PCR",
    "PD1", "PDA", "PDC", "PEO", "PES", "PID", "PKG", "PM1", "PMT", "PR1", "PRA", "PRB",
    "PRC", "PRD", "PRT", "PSG", "PSH", "PSL", "PSS", "PTH", "PV1", "PV2", "PYE", "QAK",
    "QID", "QPD", "QRD", "QRF", "QRI", "RCP", "RDF", "RDT", "REL", "RF1", "RFI", "RGS",
    "RMI", "ROL", "RQ1", "RQD", "RX1", "RXA", "RXC", "RXD", "RXE", "RXG", "RXO", "RXR",
    "RXV", "SAC", "SCD", "SCH", "SCP", "SDD", "SFT", "SGH", "SGT", "SHP", "SID", "SLT",
    "SPM", "SPR", "STF", "STZ", "TCC", "TCD", "TQ1", "TQ2", "TXA", "UAC", "UB1", "UB2",
    "URD", "URS", "VAR", "VND", "VTQ",
];

/// Whether HL7 v2 defines a segment of this name, in any release from 2.1 to
/// 2.9.
///
/// The case matters, and nothing is trimmed: `pid` and `PID ` are not segment
/// names. A site's own Z-segment is not a standard one.
///
/// ```
/// use hl7_2_redact::is_standard_segment_name;
///
/// assert!(is_standard_segment_name("PID"));
/// assert!(!is_standard_segment_name("LEE"));
/// assert!(!is_standard_segment_name("ZPD"));
/// ```
#[must_use]
pub fn is_standard_segment_name(name: &str) -> bool {
    STANDARD.binary_search(&name).is_ok()
}

/// Whether `name` has the shape of a site's own segment: `Z`, then two
/// capital letters or digits.
pub(crate) fn is_site_segment_name(name: &str) -> bool {
    name.len() == 3
        && name.starts_with('Z')
        && name
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_sorted_so_every_name_in_it_is_found() {
        assert!(STANDARD.is_sorted_by(|a, b| a < b), "sorted, no duplicates");
        for name in STANDARD {
            assert!(is_standard_segment_name(name), "{name}");
            assert_eq!(name.len(), 3, "{name}");
            assert!(!name.starts_with('Z'), "{name} is a site's to define");
        }
    }

    #[test]
    fn a_site_segment_name_is_z_and_two_capitals_or_digits() {
        for name in ["ZPD", "Z01", "ZZZ"] {
            assert!(is_site_segment_name(name), "{name}");
        }
        for name in ["", "Z", "ZP", "ZPDX", "Zoe", "ZP ", "APD", "Zé"] {
            assert!(!is_site_segment_name(name), "{name}");
        }
    }
}
