(golden)
(camcraft 1.2.3+0123abc)
G90 G94 G17
G21
(Tools)
(T3 - 6mm ball [carbide])
(Work zero G54: stock, front left corner, bottom)
(Z0 is on the bed, under the stock. Touch off Z on the bed.)
(finish - parallel - T3 G54)
M5
G53 G0 Z0
(fit tool 3: 6mm ball [carbide])
T3
M0
G54
S18000 M3
M8
G0 Z25
X0 Y0
X-12.346 Y7.5
G1 Z1 F250
Z0
X10 F1200
Y9.5
G17 G2 X12 Y11.5 I2 J0
G3 X12 Y7.5 Z-0.5 I0 J-2 F400
G3 X12 Y11.5 Z-1 I0 J2
G18 G2 X13 Z-2 I1 K0 F1200
G1 X10 Y9.5 Z-2.5 F800
Z25 F900
M9
G17
M5
G53 G0 Z0
M30
