noten = [2, 1, 3, 2, 4]
summe = 0

for note in noten:
    summe += note

durchschnitt = summe / len(noten)
print("Durchschnitt:", round(durchschnitt, 2))

if durchschnitt <= 2.5:
    print("gut")
elif durchschnitt <= 3.5:
    print("befriedigend")
else:
    print("üben")
