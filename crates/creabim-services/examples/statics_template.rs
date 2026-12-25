fn main() {
    let head = "# Parametre statiky z noriem (CreaBIM, príprava 2026-12-03). Hodnoty sa doplnia z noriem STN EN 1990, 1991-1-1, 1991-1-3, 1991-1-4, 338, 1995-1-1, 1992-1-1 s NA; prázdna bunka = doplní sa z normy. Súkromný súbor, nepatrí do repozitára.\n";
    print!(
        "{head}{}",
        creabim_core::fireparams::write(&creabim_services::statics::template())
    );
}
