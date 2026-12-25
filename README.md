# RDZA — menedżer pakietów i aplikacji

[English](README.en.md)

RDZA to menedżer pakietów napisany w Rust, inspirowany apt, Pop!_Shop i pip. Obsługuje lokalne pakiety, źródła Git, zdalny indeks pakietów, zależności semver oraz aplikacje Rust, Python, Node.js, Kotlin, C i natywne binaria.

## Budowanie i testy

```sh
cargo test
cargo build --release
```

## Interfejs interaktywny

Uruchom `rdza tui` (alias `rdza ui`), aby otworzyć terminalowy menedżer pakietów w stylu aptitude. Obsługuje przeglądanie rejestru i pakietów lokalnych, filtrowanie, odświeżanie, instalowanie oraz usuwanie z potwierdzeniem.

Skróty: `↑/↓` lub `j/k` — wybór, `/` — wyszukiwanie, `Tab` — wszystkie/zainstalowane, `i` — instalacja, `d` — usuwanie, `R` — odświeżenie, `q` — wyjście.

## Polecenia menedżera pakietów RDZA

```sh
rdza install <PAKIET[@WERSJA]|ŚCIEŻKA|GIT_URL>
rdza remove <PAKIET>          # alias: uninstall
rdza update [PAKIET]           # alias: upgrade; bez nazwy aktualizuje wszystkie
rdza search <TEKST>
rdza info <PAKIET>             # alias: show
rdza list                      # alias: ls
rdza refresh                   # pobierz aktualne metadane rejestru
rdza plan <PAKIET[@WERSJA]>     # sprawdź zależności i wymagania przed instalacją
rdza repo list|add|remove       # zarządzanie wieloma rejestrami
rdza key list|add|remove        # klucze zaufanych podpisów
rdza profile list|show|install <FILE>
rdza doctor                     # diagnostyka środowiska
rdza lock                       # zapisz graf zależności do rdza.lock
rdza sync                       # instaluj dokładne wersje z rdza.lock
rdza history                    # historia transakcji
rdza download <PAKIET[@WERSJA]>
rdza outdated
rdza check
rdza freeze
rdza cache list
rdza cache clean
rdza run <APLIKACJA> [ARGUMENTY...]
rdza registry
```

download zapisuje archiwum weryfikowane SHA-256 do lokalnego cache, ale go nie instaluje. check sprawdza, czy zależności zainstalowanych pakietów mają zgodne wersje. freeze wypisuje zainstalowane pakiety w formacie nazwa==wersja. lock rozwiązuje zależności bieżącego projektu i zapisuje dokładne wersje do rdza.lock.

## Profile pakietów

Pliki profili TOML mogą definiować zestawy pakietów:

```toml
name = "rust-dev"
description = "Rust development tools"
packages = ["rdza-core@^0.3", "odrdza-backend@^0.1"]
```

Użyj `rdza profile list`, `rdza profile show profiles/rust-dev.toml` albo `rdza profile install profiles/rust-dev.toml`. Cały profil przechodzi preflight i jest instalowany jako jedna transakcja.

## Wymagania systemowe i instalacja transakcyjna

Manifest pakietu może deklarować wymagania hosta:

```toml
[requirements]
tools = ["git", "cargo"]
runtimes = ["python3"]
libraries = ["openssl", "zlib"]
```

Przed instalacją RDZA sprawdza dostępność programów w `PATH`, biblioteki przez `pkg-config`, pobiera i weryfikuje SHA-256 archiwów oraz rozwiązuje zależności rekurencyjnie. Wypisuje plan instalacji zależności w kolejności od najgłębszych. W TUI plan wymaga potwierdzenia. W razie błędu instalacji transakcja usuwa nowe pakiety, pozostawiając wcześniejszy stan.

`rdza remove` blokuje usuwanie pakietu, jeśli inny zainstalowany pakiet go wymaga. `rdza doctor` sprawdza środowisko i spójność instalacji. `rdza lock` eksportuje migawkę zainstalowanych wersji do `rdza.lock`.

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
- `crossterm` — obsługa klawiatury, kolorów i trybu terminalowego dla RDZA TUI.
- `base64`, `ed25519-dalek` — klucze zaufane i weryfikacja podpisów indeksu Ed25519.

## Backend budowania OdRdza

OdRdza jest backendem budowania, takim jak CMake lub Make. Plik OdRdza.rdza opisuje wymagane narzędzia, biblioteki systemowe oraz sekwencje poleceń build/clean. Backend można wybrać automatycznie przez obecność pliku albo jawnie: `rdza build --system odrdza`.

Przykład: sekcje `[dependencies]`, `[build]` i `[clean]` w pliku OdRdza.rdza. Narzędzia są sprawdzane w PATH; biblioteki natywne są sprawdzane przez pkg-config. Sekcja dependencies.steps uruchamia pobieranie zależności przez natywne menedżery, np. cargo fetch, npm ci lub pip. OdRdza uruchamia programy bez powłoki, z osobnymi argumentami. Nie instaluje systemowych pakietów automatycznie — należy je zainstalować menedżerem pakietów danej platformy.

## Podpisy rejestrów

RDZA obsługuje podpisy indeksu Ed25519. Dodaj zaufany klucz publiczny (32 bajty zakodowane Base64):

```sh
rdza key add rdza-main <BASE64_PUBLIC_KEY>
```

W `~/.rdza/config.toml` ustaw:

```toml
require_signatures = true
```

Indeks podpisany zawiera pole `signature` z `key_id` i `signature`. Podpis jest liczony z kanonicznego JSON tablicy `packages` wygenerowanego przez `serde_json::to_vec(packages)`. Bez wymuszenia podpisów indeksy bez podpisu są akceptowane z ostrzeżeniem; dla produkcyjnego użycia włącz `require_signatures`.

## Transport Tor

RDZA może kierować pobieranie indeksów i archiwów przez lokalny proxy Tor SOCKS5 z zdalnym rozwiązywaniem DNS:

```sh
rdza transport-tor on
rdza transport-tor on socks5h://127.0.0.1:9050
rdza transport-tor status
rdza transport-tor test
rdza transport-tor off
```

Wymaga działającego Tor (np. lokalny daemon na porcie 9050 lub Tor Browser na 9150). Ustawienie zapisuje się w `~/.rdza/config.toml` w sekcji `[transport]`. Można użyć `RDZA_TOR_PROXY` do nadpisania proxy. RDZA nie uruchamia ani nie instaluje Tor automatycznie. Weryfikacja TLS pozostaje włączona. Transport obejmuje żądania HTTP(S) wykonywane przez klienta RDZA; nie tuneluje poleceń Git uruchamianych jako zewnętrzne procesy.

## Bezpieczeństwo i ograniczenia

RDZA sprawdza SHA-256 archiwów, waliduje ścieżki archiwum i odrzuca linki symboliczne/twarde. Instalacja domyślnie działa w `~/.rdza`; `RDZA_HOME` zmienia prefiks.

RDZA obsługuje podpisy indeksów Ed25519, lockfile z `rdza sync`, transakcyjny rollback i kontrolę reverse dependencies. Podpisy wymagają zaufanych kluczy oraz `require_signatures = true` dla obowiązkowej weryfikacji. Nie ma jeszcze podpisów poszczególnych archiwów, integracji z dpkg/rpm ani GUI sklepu. Bezpośrednie instalacje Git nie mają jeszcze pinningu commita ani weryfikacji podpisu.

## Backendy budowania

RDZA obsługuje Cargo, CMake, Make, npm, Python, Gradle/Kotlin oraz OdRdza. OdRdza to konfigurowalny backend opisany w pliku OdRdza.rdza.

```sh
rdza build                         # autodetekcja
rdza build --system odrdza
rdza odrdza deps
rdza odrdza configure
rdza odrdza build
rdza odrdza test
rdza odrdza check
rdza odrdza install
rdza odrdza package
rdza odrdza clean
rdza odrdza rebuild
```

Szczegóły: docs/odrdza.md.