# RDZA / COLA — menedżer pakietów, aplikacji i narzędzi

[English](README.en.md) · [Historia zmian](CHANGELOG) · [Changelog EN](CHANGELOG.en.md) · [Integracje i narzędzia](docs/integrations-and-tools.md) · [Integrations EN](docs/integrations-and-tools.en.md)

RDZA to ekosystem do zarządzania pakietami, aplikacjami, zależnościami, indeksami i procesami budowania. Aktualny program użytkowy jest napisany w Rust i udostępnia interfejs CLI pod nazwą **COLA** (polecenie: `cola`).

Projekt jest rozwijany. Dokumentacja rozróżnia funkcje zaimplementowane, eksperymentalne i docelowe.

> **Status: pre-release.** W repozytorium znajdują się materiały wydania testowego `v0.1.2` dla Android ARM64. `Cargo.toml` deklaruje wersję pakietu `0.3.0`. Numeracja wydania i wersja pakietu nie są obecnie ujednolicone. Domyślny indeks `registry/index.json` jest pusty, dlatego instalacja z własnego rejestru wymaga skonfigurowania indeksu. Instalacja z lokalnego archiwum i źródła Git jest niezależna od zawartości domyślnego indeksu.

## Nazwy i odpowiedzialności

- **RDZA** — ekosystem menedżera pakietów: metadane, indeksy, wersje, zależności, instalacja, cache i synchronizacja.
- **COLA** — program CLI i warstwa orkiestracji. Aktualne binarium nazywa się `cola`.
- **OdRdza** — konfigurowalny backend budowania, testowania i pakowania projektów. Nie jest menedżerem pakietów ani translatorem.
- **ZŁOM** — niezależny projekt powłoki systemowej napisanej w Rust. Jest rozwijany jako osobny prototyp w katalogu `zlom/`.

Repozytorium, ekosystem i program mają odrębne nazwy. Cargo definiuje pakiet i binarium jako `cola`, wersję `0.3.0`, Rust Edition 2021 i minimalną wersję Rust 1.85.

## Funkcje COLA

COLA udostępnia następujące obszary funkcjonalności:

- Instalowanie pakietów z lokalnych archiwów `.tar.gz`, źródeł Git i skonfigurowanych rejestrów.
- Indeks pakietów zawierający nazwy, wersje semver, adresy archiwów i sumy SHA-256.
- Rekurencyjne rozwiązywanie zależności z wykrywaniem cykli.
- Plan instalacji dostępny przed wykonaniem operacji (`cola plan`).
- Wstępne sprawdzanie wymagań środowiska.
- Instalację transakcyjną i wycofywanie nowych instalacji w razie błędu.
- Kontrolę zależności odwrotnych — usuwanie pakietu wymaganego przez inny zainstalowany pakiet jest blokowane.
- Lockfile `rdza.lock`, wiele rejestrów, profile TOML, historię transakcji i cache archiwów.
- Kontrolę aktualności i spójności pakietów (`outdated`, `check`, `freeze`, `doctor`).
- Podpisy indeksów rejestrów Ed25519 i zarządzanie zaufanymi kluczami.
- Opcjonalny transport HTTP(S) przez lokalny proxy Tor SOCKS5.
- Backend budowania OdRdza i autodetekcję wybranych systemów budowania.
- Terminalowy interfejs użytkownika w stylu aptitude.
- Szyfrowanie plików w formacie age.
- Audyt narzędzi i środowiska.
- Rejestr kierunkowych tras translacji między sześcioma językami.
- Integrację z Maltego.

Obsługiwane deklaracje języków pakietów obejmują Rust, Python, Node.js, Kotlin, C, Ruby i natywne binaria. Aplikacje skryptowe deklarują runtime i entrypoint, a pakiety natywne — odpowiedni target.

## Szybki start

Wymagany jest Rust/Cargo zgodny z `rust-version` w `Cargo.toml` (Rust 1.85 lub nowszy).

```sh
cargo test
cargo build --release
./target/release/cola --help
```

Sprawdzenie zbliżone do CI:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build --release
```

Gotowa binarka testowa Android ARM64 oraz archiwum wydania `v0.1.2` znajdują się w `releases/v0.1.2/`. Katalog zawiera również sumy SHA-256 i notatki wydania.

## Polecenia

```sh
cola install <PAKIET[@WERSJA]|ŚCIEŻKA|GIT_URL>
cola remove <PAKIET>
cola update [PAKIET]
cola search <TEKST>
cola info <PAKIET>
cola list
cola refresh
cola plan <PAKIET[@WERSJA]>

cola repo list|add|remove
cola key list|add|remove
cola profile list|show|install <PLIK>

cola doctor
cola lock
cola sync
cola history
cola download <PAKIET[@WERSJA]>
cola outdated
cola check
cola freeze
cola cache list
cola cache clean
cola run <APLIKACJA> [ARGUMENTY...]
cola registry

cola tui
cola build [--system odrdza]
cola odrdza deps|configure|build|test|check|install|package|clean|rebuild

cola crypto encrypt <PLIK>
cola crypto decrypt <PLIK.age>

cola audit [--json] [--strict] [--run]
cola transport-tor on|off|status|test

cola translate routes
cola translate plan <ŹRÓDŁO> <CEL>
cola translate python2rust <wejscie.py> [wynik.rs]
```

Wybrane aliasy:

- `remove` — alias `uninstall`.
- `update` — alias `upgrade`.
- `info` — alias `show`.
- `list` — alias `ls`.
- `tui` — alias `ui`.

Znaczenie wybranych poleceń:

- `download` pobiera archiwum do cache i sprawdza SHA-256, ale go nie instaluje.
- `plan` sprawdza wymagania i prezentuje plan zależności przed instalacją.
- `lock` zapisuje rozwiązane wersje do `rdza.lock`, a `sync` odtwarza wersje z lockfile.
- `check` sprawdza zgodność zainstalowanych zależności.
- `freeze` wypisuje migawkę zainstalowanych pakietów.
- `doctor` diagnozuje środowisko i spójność instalacji.
- `remove` chroni pakiety wymagane przez inne zainstalowane pakiety.

Domyślny katalog instalacji to `~/.rdza`. Prefiks można zmienić zmienną `COLA_HOME`.

## Manifest pakietu

Archiwum pakietu zawiera manifest `rdza.toml`.

Przykład:

```toml
[package]
name = "my-app"
version = "1.0.0"
description = "Example app"
kind = "application"
language = "rust"

[application]
bin = "my-app"

[dependencies]
some-library = "^1.2"

[requirements]
tools = ["git", "cargo"]
runtimes = ["python3"]
libraries = ["openssl", "zlib"]
```

Pole `kind` może określać rodzaj pakietu, np. `library`, `application`, `plugin` lub `runtime`. Pole `language` opisuje język albo rodzaj binarium.

Dla aplikacji skryptowych manifest może deklarować runtime i entrypoint, np.:

```toml
[application]
runtime = "python3"
entrypoint = "src/main.py"
```

Dla binariów natywnych można określić target i entrypoint:

```toml
[application]
target = "aarch64-linux-android"
entrypoint = "bin/my-app"
```

Przed instalacją COLA sprawdza wymagane programy w `PATH`, a biblioteki przez `pkg-config`. COLA nie instaluje automatycznie systemowych bibliotek hosta.

Profile pakietów są plikami TOML opisującymi zestawy pakietów instalowane wspólnie.

Przykład:

```toml
name = "rust-dev"
description = "Rust development tools"
packages = ["rdza-core@^0.3", "odrdza-backend@^0.1"]
```

Instalacja profilu jest wstępnie sprawdzana i wykonywana transakcyjnie. W razie błędu nowe instalacje są wycofywane.

## Rejestry, integralność i podpisy

Domyślny indeks to `registry/index.json` w repozytorium. Obecnie jest pusty.

Adres rejestru można nadpisać zmienną `RDZA_REGISTRY` albo konfiguracją w `~/.rdza/config.toml`. Dodatkowe rejestry można dodawać poleceniem `cola repo add`.

Wpis wydania w indeksie zawiera nazwę, wersję semver, URL archiwum i sumę SHA-256. Suma archiwum jest sprawdzana przed ekstrakcją.

Indeks może być podpisany kluczem Ed25519. Przykład dodania zaufanego klucza publicznego:

```sh
cola key add rdza-main <BASE64_PUBLIC_KEY>
```

Klucz publiczny ma 32 bajty i jest przekazywany w Base64.

Wymuszanie podpisów można włączyć w `~/.rdza/config.toml`:

```toml
require_signatures = true
```

Podpis jest liczony z kanonicznej reprezentacji JSON tablicy `packages` (`serde_json::to_vec(packages)`).

Podpis indeksu i suma SHA-256 archiwum są odrębnymi mechanizmami. Aktualna implementacja weryfikuje podpis indeksu, a nie podpis wydawcy każdego archiwum. Bez wymuszenia podpisów indeks bez podpisu może być akceptowany z ostrzeżeniem.

## TUI i profile

Polecenie `cola tui` (alias `cola ui`) uruchamia interaktywny menedżer w stylu aptitude.

Dostępne obszary obejmują przeglądanie rejestru i pakietów lokalnych, filtrowanie, odświeżanie, instalowanie i usuwanie po potwierdzeniu operacji.

Skróty klawiaturowe:

- `↑` / `↓` lub `j` / `k` — wybór.
- `/` — wyszukiwanie.
- `Tab` — przełączanie widoku wszystkich i zainstalowanych pakietów.
- `i` — instalacja.
- `d` — usuwanie.
- `R` — odświeżenie.
- `q` — wyjście.

## Backend budowania i OdRdza

Wspólne polecenie `cola build` wykrywa dostępny backend lub pozwala wskazać go przez `--system`.

Ścieżki integracji obejmują Cargo, CMake, Make, npm, Python, Gradle/Kotlin i OdRdza. Dostępność zależy od narzędzi i konfiguracji hosta.

OdRdza jest konfigurowalnym backendem cyklu życia projektu opisanym w deskryptorze `OdRdza.rdza`. Obsługiwane aliasy rozszerzenia to `.rdz` i `.rsni`.

Dostępne akcje:

```sh
cola odrdza deps
cola odrdza configure
cola odrdza build
cola odrdza test
cola odrdza check
cola odrdza install
cola odrdza package
cola odrdza clean
cola odrdza rebuild
```

Recepta określa wymagane narzędzia i biblioteki oraz programy, argumenty, katalog roboczy i środowisko kroków.

Programy są uruchamiane bez pośrednictwa powłoki, z osobnymi argumentami. Katalog roboczy musi pozostać w obrębie projektu.

OdRdza nie instaluje automatycznie pakietów systemowych. Deskryptor jest wykonywalną receptą, a nie sandboxem. Należy uruchamiać wyłącznie zaufane definicje.

Szczegóły: [docs/odrdza.md](docs/odrdza.md) i [docs/rdza-build.md](docs/rdza-build.md).

## Translacja i interoperacyjność

Rodzina języków obejmuje:

- C
- Node.js
- Python
- Rust
- Kotlin
- Ruby

Rejestr opisuje 30 niezależnych tras kierunkowych. Każda trasa ma nazwę w formacie `<źródło>2<cel>`.

```sh
cola translate routes
cola translate plan python rust
cola translate python2rust wejscie.py [wyjscie.rs]
```

**30 wpisów w rejestrze nie oznacza 30 gotowych translatorów.**

Aktualnie wykonywalny jest jeden eksperymentalny adapter Python → Rust o ograniczonym zakresie. Obsługuje typowaną funkcję, parametry i wynik `int` / `bool`, pojedynczy `return`, literały, nazwy, nawiasy, minus jednoargumentowy, działania całkowitoliczbowe i ograniczoną postać `if/else`.

Nieobsługiwana składnia jest jawnie odrzucana. Pythonowy `int` ma dowolną precyzję, a mapowanie na Rust `i64` nie zachowuje obliczeń poza zakresem 64-bitowym.

Pozostałe trasy są zarejestrowane, ale niezaimplementowane. Produkcyjna obsługa każdej trasy wymaga parsera, mapowania semantyki, generatora lub bindingu, diagnostyki, testów zgodności, obsługi zależności i licencji oraz CI.

**Zasada Rust-first:** Rust jest podstawowym językiem implementacji rdzenia i domyślnym celem migracji. Pozostałe języki służą interoperacyjności, ponownemu użyciu bibliotek i migracji kodu. Preferujemy FFI/ABI, oficjalne bindingi, WebAssembly lub RPC przed przepisywaniem bibliotek.

Szczegóły: [docs/language-interop.md](docs/language-interop.md), [translations/README.md](translations/README.md) i [docs/first-adapter.md](docs/first-adapter.md).

## Android i APK

Docelowy kierunek zakłada logikę aplikacji w Rust, kompilację dla wybranych Android ABI z Android NDK, integrację JNI lub NativeActivity, dołączenie manifestu i zasobów, a następnie pakowanie, wyrównanie, podpisanie i weryfikację APK narzędziami Android SDK.

Kotlin/Java może pełnić rolę cienkiej warstwy integrującej z API platformy.

Jest to architektura docelowa, a nie deklaracja kompletnego automatycznego pipeline'u APK. Pełne wsparcie wymaga backendu, testów ABI i urządzeń lub emulatorów, weryfikacji podpisu i CI.

## Szyfrowanie plików

Polecenia `cola crypto encrypt PLIK` i `cola crypto decrypt PLIK.age` używają formatu age oraz szyfrowania hasłem (scrypt).

Hasło jest wprowadzane bez echa. Wymagane jest minimum 12 bajtów. Pliki wejściowe nie są nadpisywane, a nowe pliki na Unixie otrzymują uprawnienia `0600`.

Przykłady:

```sh
cola crypto encrypt backup.tar
cola crypto decrypt backup.tar.age
cola crypto encrypt config.toml --output config.toml.age
```

COLA korzysta ze standardowego formatu age. Nie jest to własny algorytm kryptograficzny ani mechanizm podpisywania pakietów.

Szczegóły: [docs/cola-crypto.md](docs/cola-crypto.md).

## Audyt narzędzi i modułów

```sh
cola audit
cola audit --json
cola audit --strict
cola audit --run
```

Audyt sprawdza dostępność i wersje narzędzi. Może emitować JSON, a po jawnym podaniu `--run` uruchamia skonfigurowane kontrole.

Dodatkowe moduły opisuje `cola-modules.toml`, na podstawie `cola-modules.example.toml`.

Konfiguracja audytu może uruchamiać programy z uprawnieniami użytkownika, dlatego należy używać wyłącznie zaufanych wpisów. Skanowanie Nikto wymaga jawnego, autoryzowanego celu przekazanego przez `COLA_NIKTO_TARGET`.

Szczegóły: [docs/cola-audit.md](docs/cola-audit.md).

## Transport Tor

COLA może kierować własne żądania HTTP(S) do indeksów i archiwów przez lokalny proxy Tor SOCKS5 z rozwiązywaniem DNS po stronie proxy.

```sh
cola transport-tor on
cola transport-tor on socks5h://127.0.0.1:9050
cola transport-tor status
cola transport-tor test
cola transport-tor off
```

Wymaga działającej usługi Tor. Ustawienie jest zapisywane w `~/.rdza/config.toml`. Zmienna `COLA_TOR_PROXY` może nadpisać adres proxy.

Weryfikacja TLS pozostaje włączona. Transport nie tuneluje zewnętrznych procesów Git.

## ZŁOM — niezależna powłoka (prototyp)

ZŁOM znajduje się w katalogu `zlom/` i jest rozwijany jako odrębna powłoka w Rust.

Obecny kod jest wczesnym prototypem parsera poleceń oraz elementów `sender`, `receiver`, `protocol` i `security`. Nie jest jeszcze kompletną powłoką systemową ani gotowym, bezpiecznym kanałem IPC.

ZŁOM nie jest podmodułem COLA ani OdRdza.

Wspólny kanał wymiany danych i poleceń, roboczo `/swap`, pozostaje osobnym przyszłym elementem. Jego protokół, format wiadomości, kontrolę dostępu i granice bezpieczeństwa należy ustalić przed implementacją.

## Bezpieczeństwo i ograniczenia

Projekt zawiera mechanizmy ochronne, w tym:

- sprawdzanie SHA-256 archiwów przed ekstrakcją;
- walidację ścieżek archiwum;
- odrzucanie linków symbolicznych i twardych w obsługiwanym przepływie ekstrakcji;
- opcjonalne podpisy indeksów Ed25519;
- lockfile z dokładnymi wersjami;
- kontrolę zależności odwrotnych;
- transakcyjny rollback instalacji;
- szyfrowanie plików age;
- weryfikację TLS dla transportu HTTP(S).

Nie oznacza to sandboxowania wszystkich wejść i skryptów.

Znane ograniczenia:

- brak podpisów wydawcy dla każdego archiwum;
- bezpośrednie instalacje Git nie mają pełnego pinningu commita i weryfikacji podpisu;
- recepty OdRdza i konfiguracje audytu uruchamiają programy z uprawnieniami użytkownika;
- Tor obejmuje żądania HTTP(S) wykonywane przez COLA, a nie zewnętrzne procesy Git;
- deskryptory OdRdza nie stanowią sandboxa;
- zarejestrowane trasy translacji nie są automatycznie zaimplementowanymi translatorami;
- docelowa obsługa Android APK nie oznacza kompletnego pipeline'u APK.

Nie przechowuj kluczy prywatnych, haseł ani sekretów w repozytorium.

## Struktura repozytorium

```text
src/
  main.rs
  build.rs
  odrdza.rs
  crypto.rs
  audit.rs
  tui.rs
  translations.rs
  translation_ir.rs
  i18n.rs

registry/
  index.json

translations/
docs/
integrations/
  maltego/

zlom/
  protocol/
  receiver/
  security/
  sender/
  shell/

releases/
dist/
scripts/
.github/workflows/
.gitlab-ci.yml
```

Najważniejsze obszary:

- `src/` — kod programu COLA i jego modułów.
- `translations/` — rejestr tras i dokumentacja interoperacyjności.
- `registry/` — indeks pakietów.
- `docs/` — dokumentacja techniczna.
- `integrations/maltego/` — transformy Maltego.
- `zlom/` — niezależny prototyp powłoki ZŁOM.
- `dist/` i `releases/` — artefakty i materiały wydań.
- `scripts/` — skrypty pomocnicze i synchronizacyjne.

## CI

Projekt zawiera automatyzację GitHub Actions i GitLab CI.

GitHub Actions (`.github/workflows/rdza-rust-ci.yml`) obejmuje formatowanie, Clippy, testy, build release, walidację na Chimera Linux i opcjonalny skan Nikto wyłącznie dla autoryzowanego celu stagingowego podanego ręcznie.

GitLab CI (`.gitlab-ci.yml`) zawiera job testowy `testy-rdza` uruchamiany dla push na `main` i merge requestów. Pipeline nie powinien automatycznie formatować ani wypychać zmian do repozytorium.

Rzeczywiste powodzenie testów należy potwierdzać wynikami jobów CI, a nie samą obecnością konfiguracji.

## Biblioteki

Zależności Rust są deklarowane w `Cargo.toml`. Wśród wykorzystywanych bibliotek znajdują się:

- `reqwest` — HTTP(S), rustls i SOCKS;
- `serde`, `serde_json`, `toml` — manifesty, konfiguracje i indeks;
- `semver` — wersjonowanie;
- `flate2`, `tar` — obsługa archiwów;
- `sha2` — SHA-256;
- `crossterm` — interfejs terminalowy;
- `base64`, `ed25519-dalek` — klucze i podpisy;
- `age`, `rpassword` — szyfrowanie plików i bezpieczne wprowadzanie hasła.

COLA nie zastępuje Cargo. Zarządza pakietami i aplikacjami, natomiast zależności bibliotek Rusta nadal rozwiązuje Cargo.

## Dokumentacja

- [docs/odrdza.md](docs/odrdza.md) — backend OdRdza.
- [docs/rdza-build.md](docs/rdza-build.md) — wspólny interfejs budowania.
- [docs/cola-crypto.md](docs/cola-crypto.md) — szyfrowanie plików.
- [docs/cola-audit.md](docs/cola-audit.md) — audyt narzędzi.
- [docs/language-interop.md](docs/language-interop.md) — architektura translacji.
- [docs/first-adapter.md](docs/first-adapter.md) — adapter Python → Rust.
- [docs/integrations-and-tools.md](docs/integrations-and-tools.md) — inwentaryzacja integracji i narzędzi.
- [translations/README.md](translations/README.md) — rejestr tras translacji.
- `CHANGELOG` i `CHANGELOG.en.md` — historia zmian po polsku i angielsku.

## Integracje zewnętrzne

Pełna inwentaryzacja backendów budowania, bibliotek, Chimera Linux, Maltego, Nikto, Metasploit i narzędzi forensic wraz ze statusem integracji znajduje się w [docs/integrations-and-tools.md](docs/integrations-and-tools.md).

## Licencja

MIT — zobacz [LICENSE](LICENSE).
