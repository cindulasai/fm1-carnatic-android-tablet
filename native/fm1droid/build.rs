//! Compiles the FM1 Carnatic instrument (core/, C) into the library.
fn main() {
    let core = "../../core";
    let mut b = cc::Build::new();
    b.std("gnu99").opt_level(2).flag("-ffp-contract=off").define("EN_HOST", None).warnings(false);
    // a memory fault, should there ever be one, stops the app instead of being of use to anyone
    b.flag("-fstack-protector-strong").define("_FORTIFY_SOURCE", "2");
    for i in ["src", "src/dsp", "gen"] {
        b.include(format!("{core}/firmware/{i}"));
    }
    b.file(format!("{core}/fm1_native.c"));
    for f in ["cm", "composer", "raga", "tala", "voices"] {
        b.file(format!("{core}/firmware/src/dsp/{f}.c"));
    }
    b.compile("fm1_native");
    println!("cargo::rerun-if-changed={core}");
}
