# RDZA — menedżer pakietów i aplikacji

[English](README.en.md)

COLA to menedżer pakietów napisany w Rust, inspirowany apt, Pop!_Shop i pip. Obsługuje lokalne pakiety, źródła Git, zdalny indeks pakietów, zależności semver oraz aplikacje Rust, Python, Node.js, Kotlin, C, Ruby i natywne binaria.

## Budowanie i testy

```sh
cargo test
cargo build --release
```

## Architektura Rust-first i Android

Rust jest podstawowym językiem implementacji COLA, RDZA i OdRdza. Pozostałe języki są obsługiwane przez warstwę integracji i migracji; nie są równorzędnymi językami implementacji rdzenia. Kotlin jest ważnym celem interoperacyjności i konkurencji na Androidzie: docelowo logika aplikacji ma być możliwa do napisania w Rust.

Docelowy proces APK w RDZA/OdRdza: kompilacja Rust dla wybranych Android ABI z użyciem Android NDK, integracja JNI/NativeActivity, dołączenie manifestu i zasobów, pakowanie, wyrównanie, podpisanie i weryfikacja APK narzędziami Android SDK. Kotlin/Java może pełnić rolę cienkiego mostu do API platformy. To kierunek architektury — pełne wsparcie wymaga jeszcze kompletnego backendu, testów ABI, pakowania, podpisu i CI.

## Translacja języków

```sh
cola translate routes
cola translate plan python rust
cola translate python2rust input.py [output.rs]
```

Rejestr obejmuje 30 kierunkowych tras między C, Node.js, Pythonem, Rustem, Kotlinem i Ruby. Obecnie wykonywalny jest wyłącznie eksperymentalny adapter Python → Rust, z ograniczonym podzbiorem opisanym w `docs/first-adapter.md`; pozostałe trasy są jawnie oznaczone jako niezaimplementowane.

## Interfejs interaktywny

Uruchom `cola tui` (alias `cola ui`), aby otworzyć terminalowy menedżer pakietów w stylu aptitude. Obsługuje przeglądanie rejestru i pakietów lokalnych, filtrowanie, odświeżanie, instalowanie oraz usuwanie z potwierdzeniem.

Skróty: `↑/↓` lub `j/k` — wybór, `/` — wyszukiwanie, `Tab` — wszystkie/zainstalowane, `i` — instalacja, `d` — usuwanie, `R` — odświeżenie, `q` — wyjście.

## Polecenia menedżera pakietów COLA

```sh
cola install <PAKIET[@WERSJA]|ŚCIEŻKA|GIT_URL>
cola remove <PAKIET>          # alias: uninstall
cola update [PAKIET]           # alias: upgrade; bez nazwy aktualizuje wszystkie
cola search <TEKST>
cola info <PAKIET>             # alias: show
cola list                      # alias: ls
cola refresh                   # pobierz aktualne metadane rejestru
cola plan <PAKIET[@WERSJA]>     # sprawdź zależności i wymagania przed instalacją
cola repo list|add|remove       # zarządzanie wieloma rejestrami
cola key list|add|remove        # klucze zaufanych podpisów
cola profile list|show|install <FILE>
cola doctor                     # diagnostyka środowiska
cola lock                       # zapisz graf zależności do rdza.lock
cola sync                       # instaluj dokładne wersje z rdza.lock
cola history                    # historia transakcji
cola download <PAKIET[@WERSJA]>
cola outdated
cola check
cola freeze
cola cache list
cola cache clean
cola run <APLIKACJA> [ARGUMENTY...]
cola registry
```

download zapisuje archiwum weryfikowane SHA-256 do lokalnego cache, ale go nie instaluje. check sprawdza, czy zależności zainstalowanych pakietów mają zgodne wersje. freeze wypisuje zainstalowane pakiety w formacie nazwa==wersja. lock rozwiązuje zależności bieżącego projektu i zapisuje dokładne wersje do rdza.lock.

## Profile pakietów

Pliki profili TOML mogą definiować zestawy pakietów:

```toml
name = "rust-dev"
description = "Rust development tools"
packages = ["rdza-core@^0.3", "odrdza-backend@^0.1"]
```

Użyj `cola profile list`, `cola profile show profiles/rust-dev.toml` albo `cola profile install profiles/rust-dev.toml`. Cały profil przechodzi preflight i jest instalowany jako jedna transakcja.

## Wymagania systemowe i instalacja transakcyjna

Manifest pakietu może deklarować wymagania hosta:

```toml
[requirements]
tools = ["git", "cargo"]
runtimes = ["python3"]
libraries = ["openssl", "zlib"]
```

Przed instalacją COLA sprawdza dostępność programów w `PATH`, biblioteki przez `pkg-config`, pobiera i weryfikuje SHA-256 archiwów oraz rozwiązuje zależności rekurencyjnie. Wypisuje plan instalacji zależności w kolejności od najgłębszych. W TUI plan wymaga potwierdzenia. W razie błędu instalacji transakcja usuwa nowe pakiety, pozostawiając wcześniejszy stan.

`cola remove` blokuje usuwanie pakietu, jeśli inny zainstalowany pakiet go wymaga. `cola doctor` sprawdza środowisko i spójność instalacji. `cola lock` eksportuje migawkę zainstalowanych wersji do `rdza.lock`.

## Manifest pakietu

```toml
[package]
name = "my-app"
version = "1.0.0"
description = "Example app"
kind = "application" # library | application | plugin | runtime
language = "rust"     # rust | python | node | nodejs | kotlin | c | ruby | native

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
- `crossterm` — obsługa klawiatury, kolorów i trybu terminalowego dla COLA TUI.
- `base64`, `ed25519-dalek` — klucze zaufane i weryfikacja podpisów indeksu Ed25519.

## Backend budowania OdRdza

OdRdza jest backendem budowania, takim jak CMake lub Make. Plik OdRdza.rdza opisuje wymagane narzędzia, biblioteki systemowe oraz sekwencje poleceń build/clean. Backend można wybrać automatycznie przez obecność pliku albo jawnie: `cola build --system odrdza`.

Przykład: sekcje `[dependencies]`, `[build]` i `[clean]` w pliku OdRdza.rdza. Narzędzia są sprawdzane w PATH; biblioteki natywne są sprawdzane przez pkg-config. Sekcja dependencies.steps uruchamia pobieranie zależności przez natywne menedżery, np. cargo fetch, npm ci lub pip. OdRdza uruchamia programy bez powłoki, z osobnymi argumentami. Nie instaluje systemowych pakietów automatycznie — należy je zainstalować menedżerem pakietów danej platformy.

## Podpisy rejestrów

COLA obsługuje podpisy indeksu Ed25519. Dodaj zaufany klucz publiczny (32 bajty zakodowane Base64):

```sh
cola key add rdza-main <BASE64_PUBLIC_KEY>
```

W `~/.rdza/config.toml` ustaw:

```toml
require_signatures = true
```

Indeks podpisany zawiera pole `signature` z `key_id` i `signature`. Podpis jest liczony z kanonicznego JSON tablicy `packages` wygenerowanego przez `serde_json::to_vec(packages)`. Bez wymuszenia podpisów indeksy bez podpisu są akceptowane z ostrzeżeniem; dla produkcyjnego użycia włącz `require_signatures`.

## Transport Tor

COLA może kierować pobieranie indeksów i archiwów przez lokalny proxy Tor SOCKS5 z zdalnym rozwiązywaniem DNS:

```sh
cola transport-tor on
cola transport-tor on socks5h://127.0.0.1:9050
cola transport-tor status
cola transport-tor test
cola transport-tor off
```

Wymaga działającego Tor (np. lokalny daemon na porcie 9050 lub Tor Browser na 9150). Ustawienie zapisuje się w `~/.rdza/config.toml` w sekcji `[transport]`. Można użyć `COLA_TOR_PROXY` do nadpisania proxy. COLA nie uruchamia ani nie instaluje Tor automatycznie. Weryfikacja TLS pozostaje włączona. Transport obejmuje żądania HTTP(S) wykonywane przez klienta COLA; nie tuneluje poleceń Git uruchamianych jako zewnętrzne procesy.

## Bezpieczeństwo i ograniczenia

COLA sprawdza SHA-256 archiwów, waliduje ścieżki archiwum i odrzuca linki symboliczne/twarde. Instalacja domyślnie działa w `~/.rdza`; `COLA_HOME` zmienia prefiks.

COLA obsługuje podpisy indeksów Ed25519, lockfile z `cola sync`, transakcyjny rollback i kontrolę reverse dependencies. Podpisy wymagają zaufanych kluczy oraz `require_signatures = true` dla obowiązkowej weryfikacji. Nie ma jeszcze podpisów poszczególnych archiwów, integracji z dpkg/rpm ani GUI sklepu. Bezpośrednie instalacje Git nie mają jeszcze pinningu commita ani weryfikacji podpisu.

## Backendy budowania

COLA obsługuje Cargo, CMake, Make, npm, Python, Gradle/Kotlin oraz OdRdza. OdRdza to konfigurowalny backend opisany w pliku OdRdza.rdza.

```sh
cola build                         # autodetekcja
cola build --system odrdza
cola odcola deps
cola odcola configure
cola odcola build
cola odcola test
cola odcola check
cola odcola install
cola odcola package
cola odcola clean
cola odcola rebuild
```

Szczegóły: docs/odrdza.md.

## Szyfrowanie plików

COLA ma wbudowane szyfrowanie plików w formacie age: `cola crypto encrypt PLIK` i `cola crypto decrypt PLIK.age`. Hasło jest pobierane bez wyświetlania na ekranie, pliki wyjściowe nie są nadpisywane, a na Unixie otrzymują uprawnienia `0600`. To szyfrowanie plików, niezależne od podpisywania indeksów pakietów Ed25519. Szczegóły: `docs/cola-crypto.md`.


## Translacja i integracja wielojęzyczna

COLA rejestruje 30 kierunkowych tras między C, Node.js, Pythonem, Rustem, Kotlinem i Ruby. Każda trasa ma własną nazwę modułu `<źródło>2<cel>`. Sprawdź rejestr poleceniem `cola translate routes`; szczegóły architektury i zasady integracji bibliotek znajdują się w `docs/language-interop.md` oraz `translations/README.md`. Rejestr tras nie oznacza jeszcze, że wszystkie translatory są zaimplementowane — trasa jest produkcyjnie wspierana dopiero po dodaniu frontendu/parsera, mapowania semantyki, generatora/bindingu, testów zgodności i CI. Biblioteki zewnętrzne powinny być najpierw integrowane przez FFI/ABI, oficjalne bindingi lub WebAssembly, zamiast automatycznie przepisywane.


## Pierwszy działający port: Python → Rust

Status: eksperymentalny, z ograniczonym i jawnie opisanym zakresem. Polecenia: `cola translate python2rust wejscie.py` (wynik na stdout) albo `cola translate python2rust wejscie.py wynik.rs`. Obsługiwany jest jeden typowany funkcją plik: jawnie typowane parametry i wynik (`int` → `i64`, `bool` → `bool`), pojedyncza instrukcja `return`, literały, nazwy, nawiasy, minus jednoargumentowy oraz działania całkowitoliczbowe `+`, `-`, `*`. Nieobsługiwane konstrukcje są odrzucane. Szczegóły: `docs/first-adapter.md`.

Ograniczenie semantyczne: Pythonowe `int` ma dowolną precyzję, a ten adapter mapuje je na Rust `i64`. Nie zachowuje więc obliczeń poza zakresem 64-bitowym ani semantyki liczb nieograniczonych. Trasa pozostaje eksperymentalna; nie używać jej do kodu wymagającego dowolnej precyzji.
