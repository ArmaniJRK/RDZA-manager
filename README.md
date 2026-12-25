# RDZA — menedżer pakietów i aplikacji

[English](README.en.md)

RDZA to menedżer pakietów napisany w Rust, inspirowany apt, Pop!_Shop i pip. Obsługuje lokalne pakiety, źródła Git, zdalny indeks pakietów, zależności semver oraz aplikacje Rust, Python, Node.js, Kotlin, C i natywne binaria.

## Budowanie i testy

```sh
cargo test
cargo build --release
```

## Polecenia

```sh
rdza init my-app
rdza install ./my-app
rdza install https://gitlab.com/group/package.git
rdza install my-library@^1.2
rdza search editor
rdza info my-library
rdza list
rdza update
rdza update my-library
rdza run my-app --help
rdza remove my-app
rdza registry
```

## Manifest pakietu

```toml
[package]
name = "my-app"
version = "1.0.0"
description = "Example app"
kind = "application" # library | application | plugin | runtime
language = "rust"     # rust | python | node | kotlin | c | native

[application]
bin = "my-app"
# dla aplikacji skryptowych: runtime = "python3", entrypoint = "src/main.py"
# dla binariów native: target = "aarch64-linux-android", entrypoint = "bin/my-app"

[dependencies]
some-library = "^1.2"
```

Aplikacje inne niż Rust muszą jawnie deklarować runtime i entrypoint. Pakiety native muszą deklarować dokładny target.

## Rejestr zdalny

Domyślny indeks: `registry/index.json`. Można go nadpisać przez zmienną `RDZA_REGISTRY` albo `~/.rdza/config.toml`.

Każde wydanie w indeksie zawiera nazwę, wersję semver, URL archiwum i SHA-256. Suma jest sprawdzana przed ekstrakcją. Archiwa zawierają `rdza.toml`; zależności są rozwiązywane rekurencyjnie, a cykle wykrywane.

## Biblioteki menedżera

Zależności Rust są deklarowane w `Cargo.toml`:
- `reqwest` — pobieranie indeksu i paczek HTTPS (rustls).
- `serde`, `serde_json`, `toml` — manifesty i indeks.
- `semver` — wersje i zakresy zależności.
- `flate2`, `tar` — archiwa `.tar.gz`.
- `sha2` — weryfikacja SHA-256.
- `tempfile` — izolowane katalogi w testach.

## Backend budowania OdRdza

OdRdza jest backendem budowania, takim jak CMake lub Make. Plik OdRdza.rdza opisuje wymagane narzędzia, biblioteki systemowe oraz sekwencje poleceń build/clean. Backend można wybrać automatycznie przez obecność pliku albo jawnie: `rdza build --system odrdza`.

Przykład: sekcje `[dependencies]`, `[build]` i `[clean]` w pliku OdRdza.rdza. Narzędzia są sprawdzane w PATH; biblioteki natywne są sprawdzane przez pkg-config. OdRdza uruchamia programy bez powłoki, z osobnymi argumentami. Nie instaluje systemowych pakietów automatycznie — należy je zainstalować menedżerem pakietów danej platformy.

## Bezpieczeństwo i ograniczenia

RDZA sprawdza SHA-256 archiwów, waliduje ścieżki archiwum i odrzuca linki symboliczne/twarde. Instalacja domyślnie działa w `~/.rdza`; `RDZA_HOME` zmienia prefiks.

Na tym etapie nie ma jeszcze podpisów wydawcy, kompletnego lockfile, transakcyjnego rollbacku, kontroli reverse dependencies, integracji z dpkg/rpm ani GUI sklepu. Bezpośrednie instalacje Git nie mają jeszcze pinningu commita ani weryfikacji podpisu.

## Podsystem budowania: rdza-build

RDZA zawiera moduł `rdza-build`, który udostępnia wspólne polecenia budowania i czyszczenia projektu. Backend jest wykrywany automatycznie na podstawie plików projektu albo jawnie wybierany.

```sh
rdza build
rdza build --system cmake
rdza build --system make
rdza build --system cargo
rdza build --system npm
rdza build --system python
rdza build --system gradle
rdza clean
rdza clean --system cmake
rdza build --dir ./ścieżka/do/projektu
```

Obsługiwane backendy: Cargo, CMake, Make, npm, Python oraz Gradle (w tym projekty Kotlin). Dla CMake moduł konfiguruje katalog `build/`, a następnie uruchamia kompilację Release. Argumenty po opcjach RDZA są przekazywane do backendu.

Można ustawić backend w manifeście:

```toml
[build]
system = "cmake" # auto | cargo | cmake | make | npm | python | gradle
```

Moduł nie instaluje automatycznie zewnętrznych toolchainów. Wymagane narzędzie (np. `cmake`, `make`, `cargo`, `npm` lub `gradle`) musi być dostępne w systemie.


## Format manifestu OdRdza

Nowe pakiety używają pliku `OdRdza.rdza` (składnia TOML). Zawiera on metadane pakietu, zależności, konfigurację aplikacji i backend budowania. Starszy `rdza.toml` pozostaje obsługiwany dla zgodności; nowy plik ma pierwszeństwo.

```toml
[package]
name = "my-app"
version = "1.0.0"
kind = "application"
language = "rust"

[dependencies]
some-library = "^1.2"

[build]
system = "cargo"
```

Utwórz manifest poleceniem `rdza init [KATALOG]`. Język pomocy wybiera zmienna `RDZA_LANG=pl` lub `RDZA_LANG=en`.
