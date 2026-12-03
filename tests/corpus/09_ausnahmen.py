def teile(a, b):
    try:
        ergebnis = a / b
    except ZeroDivisionError:
        print("Durch null geht nicht.")
        return None
    else:
        return ergebnis
    finally:
        print("fertig mit", a, b)


print(teile(6, 3))
print(teile(1, 0))


def als_zahl(text):
    try:
        return int(text)
    except ValueError as fehler:
        print("Fehler:", fehler)
        return 0


def pruefe(zahl):
    if zahl < 0:
        raise ValueError("negativ")
    return zahl


print(als_zahl("12") + als_zahl("zwölf"))

try:
    pruefe(als_zahl("-3"))
except ValueError as fehler:
    print(fehler)
