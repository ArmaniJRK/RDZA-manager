# COLA Maltego integration

This integration exposes a passive COLA package-summary transform through the official Maltego Python transform SDK.

- It performs no external lookups and does not scan hosts.
- It does not require API keys for the included transform.
- Add the transform server's `/seed` URL to Maltego Graph after starting `python transform.py` in an environment with `requirements.txt` installed.
- Run local tests with `python -m unittest -v`.

Any future OSINT/network transforms must be opt-in, rate-limited, and restricted to assets the operator is authorized to investigate.
