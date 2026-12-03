geheim = 37
versuche = 0

while True:
    tipp = int(input("Dein Tipp: "))
    versuche += 1
    if tipp < geheim:
        print("zu klein")
        continue
    if tipp > geheim:
        print("zu groß")
        continue
    break

print(f"Richtig nach {versuche} Versuchen.")
