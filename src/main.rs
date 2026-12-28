// No extra console window next to the preview.
#![windows_subsystem = "windows"]

fn main() {
    nih_plug::nih_export_standalone::<corruption::Corrupt>();
}
