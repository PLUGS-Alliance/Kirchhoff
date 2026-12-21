| `schematic` | Is everything wired, insulated, and inside its voltage limits? | The proved `circuit` crate |
| `firmware` | Does the real program start, wait its five minutes, keep its time and fail safe? | The program's own bytes, on a model of the chip |
| `trip` | Does the inverter let go in time in every island that we can find, and hold on when the mains are healthy? | The same program on the same chip, against a model of the house in Rattle |
| `relay` | Does a sound inverter start, is a welded or a dead contact caught first, do the contacts meet near a crossing of the mains, and are they open soon after a trip? | The control code against the same model of the house |
| `jump` | Is the power gone within 17 ms of a voltage jump, are the blades safe soon after the plug is pulled, and how high does the voltage go in the house, and for how long, when the mains go and little load stays? | The same. The limits for the house are IEEE 1547's, as a talk quotes them |
| `sun` | Does it take what the panel can give, in any light and under clouds, and does it start slowly? | The same, with a panel that follows the light |
| `house` | Does it let go with a second inverter, or with one of four kinds of motor in the house? | The same |
| `wave` | Is the current clean from a quarter load to full, and how much direct current is in it? | The same |
| `circuit` | Do the real part values do what the other stations took as given? | ngspice, outside the stack. The station checks its answers |
| `board` | Can it be placed and routed with every distance, width and joint? | A search finds a board. The proved `board` crate takes it or refuses it |
| `factory` | Do the Gerber, drill, parts and placement files say the same board? | The station reads its own files back and measures them |
| `heat` | Is each part below its ceiling, in still air at 50 °C? | The station solves the heat. The proved `circuit` crate judges the answer |
