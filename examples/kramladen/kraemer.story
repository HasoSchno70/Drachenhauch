// Was der Krämer sagt (Modul story). Je Anlass ein Knoten; die Worte, mit
// denen ITEMS_REASON$ ein Nein begründet, sind hier selbst Knoten: full,
// weight, tag, need, blocked, missing.

<<declare ding = "">>
<<declare preis = 0>>

=== hallo
Krämer: Willkommen, Ida! Zieh einfach, was dir gefällt, in den Rucksack. #froh

=== gekauft
<<if dice(2) = 1>>
Krämer: {ding}, macht {preis}. Gute Wahl! #froh
<<else>>
Krämer: {preis} Münzen für {ding}. Danke! #froh
<<endif>>

=== verkauft
Krämer: {ding}? Dafür gebe ich dir {preis}. #ernst

=== geld
Krämer: {ding}? Dafür reichen deine Münzen nicht. #ernst

=== kasse
Krämer: Mehr habe ich heute nicht in der Kasse. #ernst

=== full
Krämer: Da ist kein Platz mehr. #ernst

=== weight
Krämer: Das wird zu schwer! Unter der Last knickst du mir noch ein. #staunt

=== tag
Krämer: {ding} gehört da nicht hin. #ernst

=== need
Krämer: Dafür fehlt dir die Kraft. Schau dir mal den Ring an. #ernst

=== blocked
Krämer: Die Drachenaxt braucht beide Hände, da geht kein Schild daneben. #ernst

=== missing
Krämer: Dazu fehlen dir noch Zutaten. #ernst

=== gemacht
Krämer: {ding}, selbst gemacht! Das lobe ich mir. #froh

=== wundertuete
Krämer: Und, was ist drin? {ding}! #staunt

=== zurueck
Krämer: Was nicht in den Rucksack passt, lege ich ins Regal: {ding}. #ernst
