// Modified for the Lightcorf fork (2026); original licence retained. See docs/fork-license-audit.md.
//! The integration tests, one module per file, linked into one test binary.
//! `tests/sr2_heap.rs` stays a binary of its own: it installs dhat as the global allocator.

mod body_corpus;
mod canon_pentax_corpus;
mod corpus;
mod coverage_sweep_corpus;
mod cr3_corpus;
mod cr3_variants;
mod crw_corpus;
mod crx_properties;
mod dng;
mod lossy_dng;
mod nrw_be16;
mod olympus_samsung_corpus;
mod rendered_dng;
mod robust;
mod sony_leica_corpus;
mod sony_lens_inventory;
mod sparse_corpus;
mod vendor_robust;

/// CR3 saturation recovery refines baseline EV using samples; every other header field must agree.
fn assert_probe_matches(raw: &lightcraft_raw::RawImage, mut header: lightcraft_raw::RawInfo, name: &str) {
    let full = raw.info();
    if raw.format == lightcraft_raw::RawFormat::Cr3 {
        let delta = full.color.baseline_exposure - header.color.baseline_exposure;
        assert!(delta.is_finite() && delta >= 0.0, "{name}: invalid sample-derived baseline correction {delta}");
        header.color.baseline_exposure = full.color.baseline_exposure;
    }
    assert_eq!(full, header, "{name}: header and full decode disagree");
}
