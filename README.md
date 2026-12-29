# RDZA — menedżer pakietów, aplikacji i narzędzi

[English](README.en.md) [Historia zmian](CHANGELOG) [Changelog
EN](CHANGELOG.en.md) [Integracje i narzędzia](docs/integrations-and-tools.md)
[Integrations EN](docs/integrations-and-tools.en.md) EN](CHANGELOG.en.md) ·
[Integracje i narzędzia](docs/integrations-and-tools.md) · [Integrations
EN](docs/integrations-and-tools.en.md)

RDZA to ekosystem do zarządzania pakietami, aplikacjami, zależnościami i
procesami budowania. Aktualny program użytkowy jest napisany w Rust i
udostępnia CLI pod nazwą **COLA** (polecenie: `cola`). Projekt jest rozwijany;
poniżej rozdzielono funkcje zaimplementowane, eksperymentalne i docelowe.

## Nazwy i odpowiedzialności

- **RDZA** — ekosystem menedżera pakietów: metadane, indeksy,
wersje, zależności, instalacja, cache i synchronizacja.
- **COLA** — aktualny program CLI i warstwa orkiestracji.
Obecne binarium nazywa się `cola`.
- **OdRdza** — konfigurowalny backend budowania, testowania
i pakowania projektów. Nie jest menedżerem pakietów ani translatorem.
- **ZŁOM** — niezależny projekt powłoki systemowej w Rust.
Obecnie prototyp w katalogu `zlom/`, niezależny od COLA/OdRdza.

Repozytorium nazywa się RDZA-manager, ale Cargo definiuje pakiet i binarium
jako cola, wersję 0.3.0, Rust Edition 2021 i minimalny Rust 1.85. Nazwa
repozytorium, ekosystemu i programu opisują różne poziomy projektu.

## Szybki start

Wymagany jest Rust/Cargo zgodny z ustawieniem rust-version w Cargo.toml.

    cargo test
    cargo build --release
    ./target/release/cola --help

## COLA — funkcje menedżera pakietów

Program obsługuje pakiety lokalne, źródła Git, zdalny indeks, wersjonowanie
semver i zależności. Manifest rdza.rdza (własny format COLA) opisuje nazwę, wersję, rodzaj pakietu,
język, target, aplikację, zależności i wymagania środowiska.

    cola install <PAKIET[@WERSJA]|ŚCIEŻKA|GIT_URL>
    cola remove <PAKIET>          # alias: uninstall
    cola update [PAKIET]           # alias: upgrade
    cola search <TEKST>
    cola info <PAKIET>             # alias: show
    cola list                      # alias: ls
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

Znaczenie wybranych poleceń:
- download pobiera archiwum do cache i sprawdza SHA-256; nie instaluje go.
- plan sprawdza wymagania i prezentuje plan zależności przed instalacją.
- lock zapisuje rozwiązane wersje do rdza.lock; sync odtwarza wersje z
lockfile.
- check sprawdza zgodność zainstalowanych zależności; freeze wypisuje migawkę
pakietów.
- remove chroni pakiety wymagane przez inne zainstalowane pakiety.
- instalacja profilu jest wstępnie sprawdzana i wykonywana jako transakcja; w
razie błędu nowe instalacje są wycofywane.
- doctor diagnozuje środowisko i spójność instalacji.

### Rejestry, integralność i instalacja

- Wiele nazwanych rejestrów HTTPS.
- Indeks z wersjami semver, URL archiwum i SHA-256.
- Weryfikacja SHA-256 archiwum przed ekstrakcją oraz walidacja ścieżek
archiwum.
- Opcjonalne podpisy indeksu Ed25519 i zarządzanie zaufanymi kluczami.
- Wymuszanie podpisów przez require_signatures = true w bloku cola w ~/.rdza/config.rdza.
- Wykrywanie cykli zależności, kontrola reverse dependencies i transakcyjny
rollback.
- Wymagania hosta mogą deklarować tools, runtimes i libraries. Programy są
sprawdzane w PATH, biblioteki przez pkg-config; COLA nie instaluje
automatycznie systemowych bibliotek hosta.

Podpis indeksu i suma archiwum to różne mechanizmy. Aktualna implementacja
weryfikuje podpis indeksu, nie podpis wydawcy każdego archiwum. Bez wymuszenia
podpisów indeks bez podpisu może być akceptowany z ostrzeżeniem.

### TUI i profile

Polecenie cola tui (alias cola ui) uruchamia interaktywny menedżer w stylu
aptitude: przeglądanie rejestru i pakietów lokalnych, filtrowanie,
odświeżanie, instalacja i usuwanie po potwierdzeniu.

Skróty: ↑/↓ lub j/k — wybór; / — wyszukiwanie; Tab — wszystkie/zainstalowane;
i — instalacja; d — usuwanie; R — odświeżenie; q — wyjście.

Profile .rdza definiują zestawy pakietów instalowane wspólnie. Przykład
znajduje się w dokumentacji i konfiguracjach projektu.

## Backendy budowania i OdRdza

Wspólne polecenie cola build wykrywa backend lub pozwala wskazać go przez
--system. Obsługiwane ścieżki integracji obejmują Cargo, CMake, Make, npm,
Python, Gradle/Kotlin i OdRdza. Dostępność zależy od narzędzi i konfiguracji
hosta.

OdRdza jest konfigurowalnym backendem cyklu życia projektu opisanym w pliku
OdRdza.rdza. Akcje:

    cola odrdza deps
    cola odrdza configure
    cola odrdza build
    cola odrdza test
    cola odrdza check
    cola odrdza install
    cola odrdza package
    cola odrdza clean
    cola odrdza rebuild

Recepta określa wymagane narzędzia/biblioteki oraz programy, argumenty,
katalog roboczy i środowisko kroków. Programy są uruchamiane bez pośrednictwa
powłoki; katalog roboczy musi pozostać w projekcie. OdRdza nie instaluje
pakietów systemowych. Plik OdRdza.rdza jest wykonywalną receptą, a nie
sandboxem — uruchamiaj wyłącznie zaufane definicje.

## Translacja i interoperacyjność

Rodzina języków obejmuje C, Node.js, Python, Rust, Kotlin i Ruby. Rejestr
opisuje 30 niezależnych tras kierunkowych, każdą o nazwie <źródło>2<cel>.

    cola translate routes
    cola translate plan python rust
    cola translate python2rust wejscie.py [wyjscie.rs]

**30 wpisów nie oznacza 30 gotowych translatorów.** Aktualnie wykonywalny jest
eksperymentalny adapter Python → Rust o ograniczonym zakresie: typowana
funkcja, parametry i wynik int/bool, pojedynczy return, literały, nazwy,
nawiasy, minus jednoargumentowy, działania całkowitoliczbowe i ograniczona
postać if/else. Nieobsługiwana składnia jest odrzucana. Python int ma dowolną
precyzję, a mapowanie na Rust i64 jej nie zachowuje.

Pozostałe trasy są zarejestrowane, ale niezaimplementowane. Status produkcyjny
wymaga parsera, mapowania semantyki, generatora/bindingu, diagnostyki, testów
zgodności, obsługi zależności/licencji i CI. Szczegóły:
docs/language-interop.md, translations/README.md i docs/first-adapter.md.

**Zasada Rust-first:** Rust jest podstawowym językiem implementacji rdzenia i
domyślnym celem migracji. Pozostałe języki służą interoperacyjności, ponownemu
użyciu bibliotek i migracji kodu. Preferujemy FFI/ABI, oficjalne bindingi,
WebAssembly lub RPC przed przepisywaniem bibliotek.

## Android i APK

Docelowy kierunek zakłada logikę aplikacji w Rust, kompilację dla wybranych
Android ABI z Android NDK, integrację JNI/NativeActivity, dołączenie manifestu
i zasobów, a następnie pakowanie, wyrównanie, podpisanie i weryfikację APK
narzędziami Android SDK. Kotlin/Java może być cienkim mostem do API platformy.

To architektura docelowa, a nie deklaracja kompletnego automatycznego
pipeline'u APK. Pełne wsparcie wymaga backendu, testów ABI i
urządzeń/emulatorów, weryfikacji podpisu i CI.

## Szyfrowanie plików

Polecenia cola crypto encrypt PLIK i cola crypto decrypt PLIK.age używają
formatu age oraz szyfrowania hasłem (scrypt). Hasło jest wprowadzane bez echa,
wymagane jest minimum 12 bajtów, pliki wejściowe nie są nadpisywane, a nowe
pliki na Unixie otrzymują uprawnienia 0600. To nie jest własny algorytm
kryptograficzny ani mechanizm podpisywania pakietów.

    cola crypto encrypt backup.tar
    cola crypto decrypt backup.tar.age
    cola crypto encrypt config.rdza --output config.rdza.age

## Audyt narzędzi i modułów

    cola audit
    cola audit --json
    cola audit --strict
    cola audit --run

Audyt sprawdza dostępność i wersje narzędzi, może emitować JSON i — po jawnym
podaniu --run — uruchamia skonfigurowane kontrole. Dodatkowe moduły opisuje
cola-modules.rdza na podstawie cola-modules.example.rdza. Konfiguracja
uruchamia programy z uprawnieniami użytkownika, więc używaj zaufanych wpisów.
Skanowanie Nikto wymaga jawnego, autoryzowanego celu przez COLA_NIKTO_TARGET.

## Transport Tor

COLA może kierować własne żądania HTTP(S) do indeksów i archiwów przez lokalny
proxy Tor SOCKS5 z DNS po stronie proxy.

    cola transport-tor on
    cola transport-tor on socks5h://127.0.0.1:9050
    cola transport-tor status
    cola transport-tor test
    cola transport-tor off

Wymaga działającej usługi Tor. Ustawienie jest zapisywane w
~/.rdza/config.rdza; COLA_TOR_PROXY może nadpisać adres proxy. TLS pozostaje
włączony. Transport nie tuneluje zewnętrznych procesów Git.

## ZŁOM — niezależna powłoka (prototyp)

ZŁOM znajduje się w katalogu zlom/ i jest rozwijany jako odrębna powłoka w
Rust. Obecny kod jest wczesnym prototypem parsera poleceń oraz elementów
sender/receiver/protocol/security. Nie jest jeszcze kompletną powłoką
systemową ani gotowym, bezpiecznym kanałem IPC.

ZŁOM nie jest podmodułem COLA ani OdRdza. Wspólny kanał wymiany danych i
poleceń (roboczo /swap) pozostaje osobnym przyszłym elementem; jego protokół i
granice bezpieczeństwa trzeba ustalić przed implementacją.

## Układ repozytorium

- src/ — kod programu COLA.
- translations/ — rejestr tras i dokumentacja interoperacyjności.
- registry/ — indeks pakietów.
- docs/ — dokumentacja techniczna.
- zlom/ — niezależny prototyp powłoki ZŁOM.
- dist/ i releases/ — artefakty i materiały wydań.
- .github/workflows/ i .gitlab-ci.yml — automatyzacja CI.

## Bezpieczeństwo i ograniczenia

Projekt zawiera kontrolę SHA-256 archiwów, walidację ścieżek, odrzucanie
linków symbolicznych/twardych w obsługiwanym przepływie ekstrakcji, opcjonalne
podpisy indeksów Ed25519, kontrolę reverse dependencies, rollback instalacji i
szyfrowanie age. Nie oznacza to sandboxowania wszystkich wejść i skryptów.

Ograniczenia: brak podpisów wydawcy dla każdego archiwum; bezpośrednie
instalacje Git nie mają pełnego pinningu commita i weryfikacji podpisu;
recepty OdRdza i konfiguracje audytu uruchamiają programy z uprawnieniami
użytkownika; Tor obejmuje żądania HTTP(S) COLA, nie zewnętrzny Git. Nie
przechowuj kluczy, haseł ani sekretów w repozytorium.

## Dokumentacja

- docs/odrdza.md — backend OdRdza.
- docs/rdza-build.md — wspólny interfejs budowania.
- docs/cola-crypto.md — szyfrowanie plików.
- docs/cola-audit.md — audyt narzędzi.
- docs/language-interop.md — architektura translacji.
- docs/first-adapter.md — adapter Python → Rust.
- CHANGELOG i CHANGELOG.en.md — historia zmian.

## Licencja

MIT — zobacz LICENSE.

## Integracje z zewnętrznymi programami

Pełna inwentaryzacja backendów budowania, bibliotek, Chimera Linux, Maltego,
Nikto, Metasploit oraz narzędzi forensic wraz ze statusami:
[docs/integrations-and-tools.md](docs/integrations-and-tools.md).
