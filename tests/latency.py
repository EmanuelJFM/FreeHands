"""50 HTTPS round trips on loopback. The --demo server never starts the file manager."""

import secrets
import statistics
import time
from e2e import Suite

Suite.setUpClass()
try:
    Suite.admin("add", name="Descargas", path=str(Suite.path))
    folder = Suite.admin("status")["folders"][0]["id"]
    token, device = Suite().pair()
    Suite.admin("grant", id=device, folder=folder, value=True)
    Suite.admin("pause", value=False)
    times = []
    for n in range(50):
        start = time.perf_counter()
        result = Suite.call(token, "open", folder=folder, request=secrets.token_hex(16))
        assert result["status"] == "simulated"
        times.append(1000 * (time.perf_counter() - start))
    assert len(Suite.admin("status")["history"]) == 50
    print(f"n=50 median={statistics.median(times):.2f}ms p95={sorted(times)[47]:.2f}ms")
finally:
    Suite.tearDownClass()
