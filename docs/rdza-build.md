# rdza-build

Wbudowany podsystem budowania RDZA. Udostępnia `rdza build` i `rdza clean`, automatycznie wybiera backend na podstawie deskryptorów projektu i pozwala wymusić go opcją `--system` albo w sekcji `[build]` pliku `rdza.toml`.

Implementacja znajduje się w `src/build.rs`; nie jest osobnym procesem ani zewnętrzną zależnością. Wymaga jedynie narzędzi backendu obecnych w systemie.
