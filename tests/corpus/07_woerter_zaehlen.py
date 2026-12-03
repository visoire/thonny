satz = "der Hund jagt die Katze und die Katze jagt die Maus"
anzahl = {}

for wort in satz.split():
    anzahl[wort] = anzahl.get(wort, 0) + 1

haeufigste = sorted(anzahl.items(), key=lambda paar: (-paar[1], paar[0]))
for wort, wie_oft in haeufigste[:3]:
    print(f"{wort}: {wie_oft}")

lange_woerter = {wort for wort in anzahl if len(wort) > 3}
print(sorted(lange_woerter))
print(sum(wie_oft for wie_oft in anzahl.values()))
print({wort: len(wort) for wort in ("Maus", "Hund")})
