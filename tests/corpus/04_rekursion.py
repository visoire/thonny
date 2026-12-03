def fakultaet(n):
    if n <= 1:
        return 1
    return n * fakultaet(n - 1)


def hanoi(scheiben, von, nach, hilf, zuege):
    if scheiben == 0:
        return zuege
    hanoi(scheiben - 1, von, hilf, nach, zuege)
    zuege.append((von, nach))
    hanoi(scheiben - 1, hilf, nach, von, zuege)
    return zuege


print(fakultaet(5))
print(hanoi(3, "A", "C", "B", []))
