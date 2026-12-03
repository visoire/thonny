class Tier:
    """Ein Tier mit Namen."""

    anzahl = 0

    def __init__(self, name):
        self.name = name
        Tier.anzahl += 1

    def laut(self):
        return "..."

    def __str__(self):
        return f"{self.name} sagt {self.laut()}"


class Hund(Tier):
    def __init__(self, name, trick="Sitz"):
        super().__init__(name)
        self.trick = trick

    def laut(self):
        return "Wau"

    @property
    def beschreibung(self):
        return self.name + " kann " + self.trick


tiere = [Tier("Nemo"), Hund("Rex")]
for tier in tiere:
    print(tier)

print(tiere[1].beschreibung)
print(Tier.anzahl, Tier.__doc__)
