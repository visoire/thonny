gefunden = 0


def ist_prim(n):
    if n < 2:
        return False
    teiler = 2
    while teiler * teiler <= n:
        if n % teiler == 0:
            return False
        teiler += 1
    return True


def primzahlen(grenze):
    global gefunden
    for n in range(grenze):
        if ist_prim(n):
            gefunden += 1
            yield n


liste = list(primzahlen(30))
print(liste)
print(gefunden, liste[-1] if liste else "keine")

for n in liste[:4]:
    match n % 4:
        case 1:
            art = "Rest 1"
        case 3:
            art = "Rest 3"
        case _:
            art = "gerade"
    print(n, art)

if (anzahl := len(liste)) > 5 and 0 < liste[0] <= 2 or False:
    print("mehr als fünf:", anzahl)
