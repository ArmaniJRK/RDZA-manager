# Integracje, pakiety i narzędzia zewnętrzne

Ten dokument jest inwentaryzacją integracji widocznych w bieżącym repozytorium
RDZA-manager. Rozróżnia kod wykonawczy, adaptery, sondy obecności, katalogi
metadanych i kierunki planowane. Samo wymienienie programu nie oznacza, że
COLA go instaluje, uruchamia ani zastępuje.

## 1. Integracje z systemami budowania i ekosystemami pakietów

- **Cargo / Rust** — wykrywa `Cargo.toml`, uruchamia
`cargo build --release` i `cargo clean`. Zaimplementowane.
- **CMake** — wykrywa `CMakeLists.txt`, konfiguruje katalog
`build` i buduje konfigurację Release. Zaimplementowane.
- **Make** — wykrywa `Makefile` / `GNUmakefile`, uruchamia
`make`; czyszczenie używa `make clean`. Zaimplementowane.
- **Node.js / npm** — wykrywa `package.json` i uruchamia
`npm run build`. Zaimplementowane.
- **Python** — wykrywa `pyproject.toml`, `setup.py` lub
`requirements.txt`; uruchamia `python -m build` albo `compileall`.
Zaimplementowane, zależne od projektu.
- **Gradle / Kotlin** — wykrywa pliki Gradle i wrapper;
uruchamia `gradle build`. Zaimplementowane.
- **OdRdza** — wykonuje receptę `OdRdza.rdza` i jej jawne
kroki. Zaimplementowane jako backend.

Wybór backendu może pochodzić z manifestu rdza.rdza (blok build, klucz system) albo z
opcji --system. Automatyczne wykrywanie rozpoznaje pliki charakterystyczne dla
danego ekosystemu. COLA uruchamia programy bez pośrednictwa powłoki.

### Biblioteki i zależności natywne

Manifest pakietu może deklarować wymagane narzędzia, runtime'y i biblioteki
hosta. Programy są sprawdzane przez PATH, a biblioteki natywne przez
pkg-config. COLA nie instaluje automatycznie systemowych bibliotek ani nie
gwarantuje, że każda biblioteka ma gotowy binding.

Główne biblioteki Rust widoczne w Cargo.toml:

- HTTP i transport: reqwest z rustls, SOCKS i JSON.
- Serializacja i konfiguracja: serde, serde_json oraz własny format COLA (src/format).
- Wersjonowanie i integralność: semver, sha2.
- Archiwa: tar, flate2.
- Terminal: crossterm.
- Kodowanie i podpisy: base64, ed25519-dalek.
- Szyfrowanie plików: age, rpassword.
- Testy: tempfile.

To są zależności samego programu COLA, a nie automatycznie zainstalowane
biblioteki systemowe dla dowolnych pakietów.

## 2. Chimera Linux

W kodzie audytu istnieją opcjonalne sondy obecności poleceń apk i cbuild.
Pozwalają sprawdzić, czy narzędzia Chimera Linux są dostępne na hoście. Nie
stanowią jeszcze adaptera, który zarządza repozytoriami Chimera, instaluje
pakiety przez apk lub tłumaczy zależności RDZA na pakiety Chimera.

Status: sonda narzędzi jest zaimplementowana; pełna integracja menedżera
pakietów Chimera pozostaje do wykonania.

## 3. Maltego

Katalog integrations/maltego zawiera adapter oparty na oficjalnym pakiecie
Python maltego-transforms. Udostępnia lokalną, pasywną transformację
podsumowania pakietu COLA. Nie wykonuje zewnętrznych zapytań OSINT, skanowania
hostów ani połączeń do cudzych usług. Nie wymaga kluczy API dla dołączonej
transformacji.

Testy jednostkowe obejmują tworzenie podsumowania oraz odrzucanie pustych
danych i znaków kontrolnych.

Status: istnieje kod adaptera i test; integracja jest ograniczona do lokalnej
transformacji metadanych pakietu.

## 4. Nikto

Audyt COLA potrafi wykryć instalację programu nikto i odczytać jego wersję.
Samo wykrycie nie uruchamia skanowania. Kod obsługuje jawne uruchomienie
skonfigurowanego modułu kontrolnego z --run oraz wymaga zmiennej
COLA_NIKTO_TARGET z adresem HTTP/HTTPS. Konfiguracja musi jawnie zawierać
placeholder ${COLA_NIKTO_TARGET}; cel nie jest zgadywany.

Przykładowy plik cola-modules.example.rdza nie konfiguruje skanowania Nikto.
Wbudowana sonda sprawdza tylko wersję. Nie ma automatycznego skanowania obcych
hostów.

Status: sonda wersji jest zaimplementowana; skanowanie wymaga osobnej,
świadomej konfiguracji i autoryzowanego celu.

## 5. Metasploit

Plik meth/msf-metadata.json zawiera katalog metadanych modułów Metasploit. To
dane opisowe, a nie adapter uruchamiający framework. Obecność katalogu nie
oznacza, że COLA instaluje Metasploit, ładuje moduły Ruby, wykonuje exploity
lub prowadzi sesje.

Status: katalog metadanych obecny; integracja wykonawcza z frameworkiem
Metasploit nie została potwierdzona.

## 6. Audyt, bezpieczeństwo i kryptografia

W kodzie COLA znajdują się:

- audyt dostępności narzędzi i wersji przez cola audit;
- raport tekstowy i JSON oraz tryb --strict;
- uruchamianie dodatkowych kontroli tylko po jawnym --run;
- walidacja nazw programów i bezpośrednie uruchamianie procesów,
bez interpretacji poleceń przez shell;
- SHA-256 archiwów przed rozpakowaniem;
- opcjonalne podpisy indeksu Ed25519 i zarządzanie zaufanymi kluczami;
- szyfrowanie plików w formacie age z hasłem;
- opcjonalny transport HTTP(S) przez Tor SOCKS5.

Są to funkcje COLA. Nie należy utożsamiać ich z pełnym audytem systemu,
skanerem podatności ani certyfikacją bezpieczeństwa.

## 7. Forensics i pozostałe narzędzia — status

W bieżącym drzewie repozytorium nie znaleziono potwierdzonego adaptera
wykonawczego Autopsy ani The Sleuth Kit. Nie znaleziono też potwierdzonej
integracji wykonawczej bulk_extractor, hashdeep ani binwalk.

Te narzędzia należy traktować jako kandydatów do osobnych adapterów, a nie
jako już podłączone moduły. Przyszłe adaptery powinny mieć jawne zależności,
wersje, licencje, testy, raportowanie wyników i kontrolę nad zakresem analizy.

## 8. Jak dodawać kolejne narzędzia

Dodatkowe sondy można opisać w lokalnym pliku cola-modules.rdza, kopiując
cola-modules.example.rdza. Każdy wpis określa nazwę, program, argumenty
wersji, opcjonalne argumenty kontroli i to, czy narzędzie jest wymagane. Plik
jest wykonywalną konfiguracją: używaj wyłącznie zaufanych wpisów i programów.

Minimalny przykład:

```text
module {
    name = "My tool"
    program = "my-tool"
    version_args = ["--version"]
    check_args = ["--self-test"]
    required = false
}
```

Argumenty są przekazywane bezpośrednio do programu. Nie są interpretowane
przez shell. Kontrole check_args są wykonywane wyłącznie z jawnym --run.

## 9. Zasady statusów

- **Zaimplementowane** — kod integracji istnieje w repozytorium.
- **Przetestowane** — istnieje test, który sprawdza wskazane zachowanie.
- **Sonda** — sprawdzana jest obecność lub wersja narzędzia;
nie oznacza to integracji jego funkcji.
- **Metadane** — repozytorium zawiera dane opisowe, bez uruchamiania
zewnętrznego programu.
- **Planowane** — brak kompletnego adaptera w bieżącym kodzie.

Statusy odnoszą się do zakresu opisanego przy danym narzędziu.
