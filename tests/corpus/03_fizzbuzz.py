def fizzbuzz(zahl):
    """Gibt das Wort zu einer Zahl zurück."""
    if zahl % 15 == 0:
        return "FizzBuzz"
    if zahl % 3 == 0:
        return "Fizz"
    if zahl % 5 == 0:
        return "Buzz"
    return str(zahl)


for i in range(1, 16):
    print(fizzbuzz(i), end=" ")
print()
print(fizzbuzz.__doc__)
