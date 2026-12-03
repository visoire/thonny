klasse = ["Ali", "Berta", "Cem"]
kopie = klasse[:]
alias = klasse

alias.append("Dana")
kopie[0] = "Alina"

print(klasse)
print(kopie)
print(klasse is alias, klasse is kopie)
print(klasse[1:3], klasse[::-1])

matrix = [[0] * 3 for zeile in range(2)]
matrix[1][2] = 7
print(matrix, matrix[1][0:2])

erster, *rest = klasse
print(erster, rest)
del klasse[0]
print(klasse)
