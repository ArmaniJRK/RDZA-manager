# Changelog

Wszystkie istotne zmiany w projekcie RDZA są dokumentowane w tym pliku.

## [Unreleased]

### Added
- Polecenie `rdza doctor` do diagnostyki toolchainu i zależności systemowych.
- Obsługa lokalnych archiwów TAR, TAR.GZ, TAR.XZ, TAR.ZST oraz pakietów DEB jako prywatnych pakietów RDZA.

### Security
- Walidacja ścieżek archiwów oraz odrzucanie dowiązań i specjalnych wpisów.
- Limity pobierania i rozpakowywania oraz kontrola plików wejściowych.
- Instalacja DEB bez uruchamiania skryptów maintainerów i bez zapisywania do katalogów systemowych.

### CI
- Zablokowane zależności przez `Cargo.lock` i komendy Cargo z `--locked`.
- Smoke test środowiska Termux oraz natywne zależności CI dla liblzma.
