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
rdza install ./my-app.tar
rdza install ./my-app.tar.gz
rdza install ./package.deb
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

## Instalacja z archiwów

`rdza install ./pakiet.tar` i `rdza install ./pakiet.tar.gz` instalują lokalne archiwa TAR. Archiwum musi zawierać `rdza.toml` w katalogu głównym (albo w jednym wspólnym katalogu nadrzędnym). Obsługiwane są też lokalne archiwa `.tar.xz` i `.tar.zst`.

`rdza install ./pakiet.deb` odczytuje metadane z `control` i pliki z `data.tar`. Obsługiwane są warianty `data.tar` skompresowane gzip, xz lub zstd. Pliki są rozpakowywane do prywatnego katalogu RDZA (`~/.rdza/packages` lub `RDZA_HOME`), a nie do `/usr`; skrypty maintainerów (`preinst`, `postinst`, `prerm`, `postrm`) nigdy nie są uruchamiane. Linki symboliczne/twarde i specjalne wpisy archiwum są odrzucane. Zależności systemowe z pola `Depends` nie są automatycznie instalowane — pakiet `.deb` jest przechowywany jako prywatny pakiet RDZA.

## Rejestr zdalny

Domyślny indeks: `registry/index.json`. Można go nadpisać przez zmienną `RDZA_REGISTRY` albo `~/.rdza/config.toml`.

Każde wydanie w indeksie zawiera nazwę, wersję semver, URL archiwum i SHA-256. Suma jest sprawdzana przed ekstrakcją. Archiwa zawierają `rdza.toml`; zależności są rozwiązywane rekurencyjnie, a cykle wykrywane.

## Biblioteki menedżera

Zależności Rust są deklarowane w `Cargo.toml`:
- `reqwest` — pobieranie indeksu i paczek HTTPS (rustls).
- `serde`, `serde_json`, `toml` — manifesty i indeks.
- `semver` — wersje i zakresy zależności.
- `flate2`, `xz2`, `zstd`, `tar` — archiwa gzip/xz/zstd i TAR.
- `sha2` — weryfikacja SHA-256.
- `tempfile` — izolowane katalogi w testach.

## Bezpieczeństwo i ograniczenia

RDZA sprawdza SHA-256 archiwów z rejestru, ogranicza rozmiar pobierania i rozpakowywania, waliduje ścieżki oraz odrzuca linki symboliczne/twarde. Instalacja działa w `~/.rdza`; `RDZA_HOME` zmienia prefiks. Skrypty budowania Cargo są uruchamiane tylko po jawnym ustawieniu `RDZA_ALLOW_PACKAGE_BUILD=1`.

Na tym etapie nie ma jeszcze podpisów wydawcy, kompletnego lockfile, transakcyjnego rollbacku, kontroli reverse dependencies, integracji z dpkg/rpm ani GUI sklepu. Bezpośrednie instalacje Git nie mają jeszcze pinningu commita ani weryfikacji podpisu.
