//! Python's own answers, written by spoil/make_goldens.py with tests/stations.py (Python 3.11.3, numpy 2.4.1), on
//! small inputs made from the real ones: the device's parts and types that the edits name, the lines of the
//! board that the cases pick and those beside them, two small answers of ngspice whose numbers are exact in binary,
//! and what a stand-in twin said. Each `*_SHAS` is the SHA-256 of a spoiled file; "" for a case with noise, whose
//! draws are not numpy's here.

pub const DEVICE: &str = r###"{"stage": {"switching": ["100 kHz", "K", "design"], "phases": ["2 pieces", "K", "design"], "magnetising": ["5.4 uH", "E", "design"], "primary": ["5 turns", "K", "design"], "secondary": ["18 turns", "K", "design"], "share": ["93 %", "E", "design, what leaves of what is taken, checked by the circuit check"], "link": ["1 uF", "K", "design, the circuit check and the trip station chose it over 0.68 uF: less distortion"], "leak": ["1.5 %", "?", "typical, windings in three layers"], "between": ["40 pF", "?", "typical, from the primary to the secondary of one transformer"]}, "types": {"fet-200": {"part": "IPB107N20N3 G", "maker": "Infineon", "source": "infineon", "mark": "K", "land": "TO-263", "ground": "S", "pins": [{"pin": "1", "name": "G", "role": "input", "min": "-20 V", "max": "20 V"}, {"pin": "2", "name": "D", "role": "pulls", "max": "200 V"}, {"pin": "3", "name": "S", "role": "passive"}], "heat": {"inside": ["500 mK/W", "K", "infineon, p. 2, junction to case"], "ceiling": ["150 degC", "K", "design, 25 degrees below its limit of 175"], "mass": ["1.4 g", "?", "typical"]}, "model": {"on": ["15.5 mohm", "E", "infineon, Figure 9, at 100 degC"], "charge": ["65 nC", "K", "infineon, p. 3"], "output": ["4 nF", "E", "infineon, p. 3, so at 0 V that its 401 pF at 100 V comes out"], "most_volts": ["200 V", "K", "infineon, p. 2"], "most_peak": ["352 A", "K", "infineon, p. 1"], "body": ["1 V", "K", "infineon, p. 3, typical"], "fall": ["11 ns", "K", "infineon, p. 3, typical, at 44 A"]}}, "diode-sic": {"part": "C4D02120E", "maker": "Wolfspeed", "source": "wolfspeed", "mark": "K", "land": "TO-252-diode", "ground": "K", "pins": [{"pin": "1", "name": "K", "role": "passive"}, {"pin": "2", "name": "A", "role": "passive", "min": "-1000 V"}], "heat": {"slope": ["2000 ppm", "E", "wolfspeed, p. 2, from 1.65 V at 100 degC to 1.9 V at 175 degC, at 2 A"], "inside": ["2.5 K/W", "K", "wolfspeed, p. 2"], "ceiling": ["150 degC", "K", "design, 25 degrees below its limit of 175"], "mass": ["330 mg", "?", "typical"]}, "model": {"forward": ["900 mV", "E", "wolfspeed, p. 2, so at 2 A that 1.65 V comes out, between its 1.4 V at 25 degC and 1.9 V at 175 degC"], "slope": ["375 mohm", "E", "wolfspeed, p. 2, as forward"], "junction": ["199 pF", "K", "wolfspeed, p. 2, at 0 V"], "most_volts": ["1000 V", "K", "wolfspeed, p. 1, gives 1200 V, and the drawing library goes down to -1000 V"]}}, "flyback-sense": {"part": "PQ 32/30 in N97, gapped, with a sense winding", "maker": "TDK core, wound to order", "source": "tdk-pq", "mark": "E", "land": "PQ-32-30", "sides": [{"name": "primary"}, {"name": "secondary"}, {"name": "sense"}], "pins": [{"pin": "1", "name": "PV", "role": "passive", "side": "primary"}, {"pin": "2", "name": "PV", "role": "passive", "side": "primary"}, {"pin": "3", "name": "PV", "role": "passive", "side": "primary"}, {"pin": "4", "name": "SW", "role": "passive", "side": "primary"}, {"pin": "5", "name": "SW", "role": "passive", "side": "primary"}, {"pin": "6", "name": "SW", "role": "passive", "side": "primary"}, {"pin": "12", "name": "SA", "role": "passive", "side": "secondary"}, {"pin": "11", "name": "SA", "role": "passive", "side": "secondary"}, {"pin": "9", "name": "SR", "role": "passive", "side": "secondary"}, {"pin": "8", "name": "AR", "role": "passive", "side": "sense"}, {"pin": "7", "name": "AS", "role": "passive", "side": "sense"}], "heat": {"inside": ["4 K/W", "?", "typical, winding to its face"], "ceiling": ["110 degC", "K", "design, the core loses least near 100 degC"], "mass": ["80 g", "E", "tdk-pq, core set and an estimate for copper"]}, "model": {"primary_ohms": ["4 mohm", "?", "typical, 5 turns of litz with what the frequency adds"], "secondary_ohms": ["60 mohm", "?", "typical, 18 turns of litz with what the frequency adds"], "core": ["3 kohm", "?", "typical, across the primary"], "winding": ["60 pF", "?", "typical, across the secondary"], "area": ["127.5 mm2", "K", "tdk-pq, its smallest section"], "most_flux": ["390 mT", "K", "tdk-pq, N97 at 100 degC"], "core_loss": ["5.8 W", "K", "tdk-pq, at most, for a set at 200 mT, 100 kHz and 100 degC"], "steep": ["250 %", "E", "typical, how the loss grows with the flux"]}}, "flyback": {"part": "PQ 32/30 in N97, gapped", "maker": "TDK core, wound to order", "source": "tdk-pq", "mark": "E", "land": "PQ-32-30", "sides": [{"name": "primary"}, {"name": "secondary"}, {"name": "sense"}], "pins": [{"pin": "1", "name": "PV", "role": "passive", "side": "primary"}, {"pin": "2", "name": "PV", "role": "passive", "side": "primary"}, {"pin": "3", "name": "PV", "role": "passive", "side": "primary"}, {"pin": "4", "name": "SW", "role": "passive", "side": "primary"}, {"pin": "5", "name": "SW", "role": "passive", "side": "primary"}, {"pin": "6", "name": "SW", "role": "passive", "side": "primary"}, {"pin": "12", "name": "SA", "role": "passive", "side": "secondary"}, {"pin": "11", "name": "SA", "role": "passive", "side": "secondary"}, {"pin": "9", "name": "SR", "role": "passive", "side": "secondary"}, {"pin": "8", "name": "AR", "role": "unused", "side": "sense"}, {"pin": "7", "name": "AS", "role": "unused", "side": "sense"}], "heat": {"inside": ["4 K/W", "?", "typical, winding to its face"], "ceiling": ["110 degC", "K", "design, the core loses least near 100 degC"], "mass": ["80 g", "E", "tdk-pq, core set and an estimate for copper"]}, "model": {"primary_ohms": ["4 mohm", "?", "typical, 5 turns of litz with what the frequency adds"], "secondary_ohms": ["60 mohm", "?", "typical, 18 turns of litz with what the frequency adds"], "core": ["3 kohm", "?", "typical, across the primary"], "winding": ["60 pF", "?", "typical, across the secondary"], "area": ["127.5 mm2", "K", "tdk-pq, its smallest section"], "most_flux": ["390 mT", "K", "tdk-pq, N97 at 100 degC"], "core_loss": ["5.8 W", "K", "tdk-pq, at most, for a set at 200 mT, 100 kHz and 100 degC"], "steep": ["250 %", "E", "typical, how the loss grows with the flux"]}}}, "parts": {"R1": {"type": "resistor-3W", "value": "3.9 kohm", "ohms": "3.9 kohm", "tolerance": "5 %", "pins": {"1": "CL1", "2": "PV"}}, "R3": {"type": "chip-0805", "value": "2.2 ohm", "ohms": "2.2 ohm", "tolerance": "1 %", "pins": {"1": "OG1", "2": "G1"}}, "R5": {"type": "chip-0603", "value": "10 kohm", "ohms": "10 kohm", "tolerance": "1 %", "pins": {"1": "G1", "2": "GNDP"}}, "R2": {"type": "resistor-3W", "value": "3.9 kohm", "ohms": "3.9 kohm", "tolerance": "5 %", "pins": {"1": "CL2", "2": "PV"}}, "U1": {"type": "driver", "pins": {"INA": "IN1", "INB": "IN2", "VCCI": "M33", "GND": "GNDM", "DIS": "DIS", "DT": "M33", "NC": null, "VSSB": "GNDP", "OUTB": "OG2", "VDDB": "P12", "VSSA": "GNDP", "OUTA": "OG1", "VDDA": "P12"}}, "U2": {"type": "ldo-100V", "value": "12 V", "pins": {"OUT": "P12", "FB": "FB12", "NC1": null, "GND": "GNDP", "EN": "PVA", "NC2": null, "NC3": null, "IN": "PVA"}}, "R7": {"type": "chip-0603", "value": "93.1 kohm", "ohms": "93.1 kohm", "tolerance": "1 %", "pins": {"1": "P12", "2": "FB12"}}, "D3": {"type": "diode-sic", "pins": {"K": "LINK", "A": "SA1"}}, "U4": {"type": "driver", "pins": {"INA": "AH", "INB": "AL", "VCCI": "M33", "GND": "GNDM", "DIS": "DIS", "DT": "DTA", "NC": null, "VSSB": "GNDM", "OUTB": "OAL", "VDDB": "M12", "VSSA": "KA", "OUTA": "OAH", "VDDA": "VA"}}, "R22": {"type": "shunt", "value": "20 mohm", "ohms": "20 mohm", "tolerance": "1 %", "pins": {"1": "BRET", "2": "HRET"}}, "C24": {"type": "film-x2-330", "value": "330 nF", "pins": {"1": "LF", "2": "NF"}}, "R29": {"type": "chip-0603", "value": "9.31 kohm", "ohms": "9.31 kohm", "tolerance": "1 %", "pins": {"1": "VL", "2": "GNDM"}}, "U6": {"type": "controller", "pins": {"VDD": "M33", "OSC_IN": "OSC1", "OSC_OUT": "OSC2", "NRST": "NRST", "PA0": "VL", "PA1": "VI", "PA2": null, "PA3": null, "PA4": "VN", "PA5": "VP", "PA6": "VK", "PA7": "TH", "PB0": "LED", "VSSA": "GNDM", "VDDA": "M33", "VSS": "GNDM", "PA8": "IN1", "PA9": "IN2", "PA10": "DIS", "PA11": "AH", "PA12": "AL", "SWDIO": "SWDIO", "SWCLK": "SWCLK", "PA15": "BH", "PB3": "BL", "PB4": null, "PB5": "RL1", "PB6": null, "PB7": "RL2", "BOOT0": "BOOT"}}, "R40": {"type": "chip-0603", "value": "1 kohm", "ohms": "1 kohm", "tolerance": "1 %", "pins": {"1": "LED", "2": "LEDA"}}}, "about": "a small device made from the design for the test: what the edits name"}"###;

pub const DEVICE_SHAS: &str = r###"["5619b302e1f30ddc2596cf069baf2e6143bf9d18838d369c2f42b352637f2609", "9b0ea87f7f80490894939ce825ff8372dbc6760651b820ee599c6b0aa37b1ade", "6ee2156d71e4651cf3120880f525efd8a715d0385234bd7bfa014ce0f50dff1e", "f633f151430bb67d63c3bae36366ec8d56d0f07574e1146762928aa2a611481a", "3a4d8ba2f26ced58efad60724feef2e8f1de128c070eebf3f67912cde4e5b684", "336af33d34060820462ef58656356815cd7904f638b9f5d9ae19b698163d2ce4", "ace12cea0378b0197871c5e6b6a631f416d1f45d07fa29708cb788396d26bd56", "6e2e0348fddee36dda8921a1185abc79ee8e4f56c712b4598090b1035fea6220", "d668700af26447e6f2570c9623cbf0374fccc46e3d91145bc700a91383768215", "99405683972b0dad56d73ddec4b681b5a82a4bc830fb5073ef20e8bd4f671fbd", "2ba806f856fa8399c2d54b7f59a61f487ac252da6d7d745871bf110be5b68dc9", "e02f12136672385d24889e6aadcd9d3faefb7a3ae93b5cae7224f512c551dd3d", "ef1b653e3c48691a019626ba4ea84286855e378ba92b47bf44072a647a51fc07", "982cce8e4faadd26064acda8f7f7afa2f926199aee4c6ba257a9282e3e8ae412", "1301e1a6c0bfb8c1c0c4fdfd74eb549c8cc2a9a8d0ced1f7de546245945748ef", "74c46af34c2d4150596d81a7960aa6d7017a578767226c72c1210ae04edb7121", "5db612a48e62f64f7dd0a494804f272c36aaea876ce85ab28940b083e3d34258", "f80bb7ce05eb531677717da6cb1816704bc047ba7e6a6275204548ba9b2903dd", "5bf09df83e6bbd130d944bccb67ff9cc45a64a69a15a64401555386811a786dc", "fea3cf661dec5cc770eb054d9b164c8610181b536772dd9ed5ed98f9ada38707", "2b7832e119a21723b6c719319fb03f764b784432972e908f999770f9b8a5808e", "9d81cb21f6c1ba89fd7ebbff77c38aca7d7b99006d247434d0e487cf70e5e388", "1ffb0f40efabe2b233b8f176bb6f38308854dc64891836e25548cc5e1e9fe166", "a19d8be4d837240e1baa7e7140fe7e0cf026f9385a5412c18c72a45fe505925a", "ef1b653e3c48691a019626ba4ea84286855e378ba92b47bf44072a647a51fc07", "f16480265e70eda38bc26bf84dafeeaa8e2a32b3d6e27375322b34a7dce9c941", "41adcae7d46a4e3b2998f4aed675dcf069f4fd1cebc545e771d720fcaf4cd041", "e6445f93e2c120b70f494497da36b05cecca1ffc51fa52889c8bdb211e8b6910", "e96499dfd394a55b6324754078cf25489bb8c9b093575756f24276106328b565", "d137ac42bca6421fe4aa62c0938558baac4dee84a691b7ca00ac1074f756f439"]"###;

pub const BOARD: &str = r###"{"tool":"new_board","args":{"name":"micro-inverter-250","width":235,"height":130}}
{"tool":"add_net","args":{"name":"PV","kind":"low","why":"phono: its short-circuit current is 9.2 A, and each phase takes 8.5 A rms","amps":10}}
{"tool":"place_part","args":{"part":"R9","x":60.8,"y":48,"turn":90}}
{"tool":"place_part","args":{"part":"D3","x":119.5,"y":77,"turn":180}}
{"tool":"place_part","args":{"part":"D4","x":119,"y":107.6,"turn":180}}
{"tool":"place_part","args":{"part":"R28","x":174.1,"y":40.6,"turn":90}}
{"tool":"place_part","args":{"part":"R29","x":174.1,"y":34.4,"turn":90}}
{"tool":"place_part","args":{"part":"C26","x":173.8,"y":31.4,"turn":90}}
{"tool":"place_part","args":{"part":"R39","x":149.2,"y":31.2,"turn":90}}
{"tool":"place_part","args":{"part":"R40","x":155.2,"y":28.8,"turn":180}}
{"tool":"place_part","args":{"part":"D8","x":153.7,"y":30.5,"turn":0}}
{"tool":"place_part","args":{"part":"R41","x":155.8,"y":24.8,"turn":270}}
{"tool":"place_part","args":{"part":"RT1","x":154.1,"y":24.7,"turn":90}}
{"tool":"place_part","args":{"part":"U7","x":144.9,"y":22.7,"turn":90}}
{"tool":"place_part","args":{"part":"C38","x":152.8,"y":33.2,"turn":0}}
{"tool":"place_part","args":{"part":"K1","x":190.6,"y":35.2,"turn":0}}
{"tool":"add_plate","args":{"net":"PVA","x0":83.9125,"y0":43.3125,"x1":84.0875,"y1":43.4875,"side":"front"}}
{"tool":"add_track","args":{"net":"PVA","x0":85.6,"y0":25.4,"x1":85.6,"y1":41.6,"width":0.25,"side":"front"}}
{"tool":"add_track","args":{"net":"PVA","x0":85.6,"y0":41.6,"x1":84,"y1":41.6,"width":0.25,"side":"front"}}
{"tool":"add_via","args":{"net":"GNDP","x":64.4,"y":40.6,"size":0.6,"drill":0.3}}
{"tool":"add_track","args":{"net":"GNDP","x0":64.4,"y0":40.6,"x1":83,"y1":40.6,"width":0.25,"side":"back"}}
{"tool":"add_plate","args":{"net":"GNDP","x0":93.7125,"y0":16.3125,"x1":93.8875,"y1":16.4875,"side":"front"}}
{"tool":"add_via","args":{"net":"G1","x":66.4,"y":16.2,"size":0.6,"drill":0.3}}
{"tool":"add_track","args":{"net":"G1","x0":66.4,"y0":16.2,"x1":116.2,"y1":16.2,"width":0.25,"side":"back"}}
{"tool":"add_track","args":{"net":"G1","x0":116.2,"y0":16.2,"x1":116.2,"y1":28.4,"width":0.25,"side":"back"}}
{"tool":"add_plate","args":{"net":"LF","x0":207.75,"y0":49.55,"x1":212.85,"y1":50.85,"side":"back"}}
{"tool":"add_plate","args":{"net":"LF","x0":207.75,"y0":49.55,"x1":209.05,"y1":68.25,"side":"back"}}
{"tool":"add_plate","args":{"net":"LF","x0":207.1,"y0":66.9,"x1":209.1,"y1":68.9,"side":"back"}}
{"tool":"add_plate","args":{"net":"VL","x0":168.5125,"y0":37.5125,"x1":168.6875,"y1":37.6875,"side":"front"}}
{"tool":"add_track","args":{"net":"VL","x0":173.4,"y0":38.8,"x1":168.6,"y1":38.8,"width":0.25,"side":"front"}}
{"tool":"add_track","args":{"net":"VL","x0":168.6,"y0":38.8,"x1":168.6,"y1":37.6,"width":0.25,"side":"front"}}
"###;

pub const BOARD_SHAS: &str = r###"["d789098dca37aca6697b2144d7608db7ff9a32ccc45da911dcef8f7fec108561", "f96afb34cabd213cd3b7e872d82051df921dd25c83b07d76871666b5b43cc3db", "fabf621d485211ea36afc5101e293685d1f25a77c331e1136c29dbb2d31da6af", "da0acd32b03996dd2e72213ee75c0955105b24451fe0ae05151e3e77aafbd1f0", "e226c7f777f9f245c6feb854ec055bf7ff771cd820dbf04ed0c7c96eb93008fb", "75b21b0f174fa7fb8aafb350cf98e48628ac9ae2eec9cc58b86550da259d98f8", "ec05e104a9e1487b03888ae6791b2425fe79b48bcc0cc0a836fdf84b5a97d712", "eaebb700e8cb2dc043e47489f672468896b683adda53334157b50d2a78f8c7e8", "1deacca9a7163c4e00dc74f8cbd0a59b3c291c65e4e2b87c38d985e855a14339", "13f68471f42903ee91439448cbde4530588e8652111ed283cd4ac054acb56332", "5ce6897d9ca6a85c3bf97853a8504cd92e0c696e1e97b1bc18e89d4b40271498", "20b8c54e7fb65265598d4eac2238b1eabcac818faa3d3191d6536623dc9e30f4", "0341b1b5544d1c4715730c74610cc20f12f3bac9ca694606667e9c281a6b739d", "01a2b6347b0bba1ffc9acf9e0c2a1395cee36f35c1b3c34e88a9f13261f8239d", "4d250298954f42a6e4ac4cba7c88b01f7634a90c0870bd25438c10fa2e7455ce", "d8b6bb56b6c1255bb27beaea739066415e2ff5755db40d275b54c2e412f7391d", "afd03302c99c8dfab58cae10198a92483e32049e66d2b5b76a28326b2b99d3b9", "05f17e03a5cf7c614957bcf8767f4f0635e6a57ce5efbaa75bf70d1de04f7fd7"]"###;

pub const HARD_HEADER: &str = r###"Title: a small answer for the test
Date: Mon Dec 21 00:00:00  2026
Plotname: Transient Analysis
Flags: real
No. Variables: 7
No. Points: 300   
Variables:
	0	time	time
	1	v(link)	voltage
	2	v(sw1)	voltage
	3	i(@q1[id])	current
	4	l1#branch	current
	5	i(@rf9[i])	current
	6	v(n1)	voltage
Binary:
"###;

pub const ISLAND_HEADER: &str = r###"Title: a small answer for the test
Date: Mon Dec 21 00:00:00  2026
Plotname: Transient Analysis
Flags: real
No. Variables: 4
No. Points: 200   
Variables:
	0	time	time
	1	v(l)	voltage
	2	i(@rf1[i])	current
	3	v1#branch	current
Binary:
"###;

pub const DECK: &str = r###"* the island that lived longest
Ropen a b 1
Vopen open 0 PWL(0 1 0.1000699208417608 1 0.10007002084176081 0)
.end
"###;

pub const PRISTINE: &str = r###"["8adde9c0cf11b199d28043b0357ce9479a9c8c43f0f7ea8991b68506cffbc531", "c25acd7da8bf9ce92940a9af12cb5fde264928402944bf2350336eb9f2f096e5"]"###;

pub const CIRCUIT_SHAS: &str = r###"[["388246c6bc79cf7ae7ea77e51e1cd355754972fe8c42c9cd6299fe14b899d26f", "c25acd7da8bf9ce92940a9af12cb5fde264928402944bf2350336eb9f2f096e5"], ["62022c0c097207e3103d13d2b317cc48565bbd92ae64f9e3a465092ef700ecd3", "c25acd7da8bf9ce92940a9af12cb5fde264928402944bf2350336eb9f2f096e5"], ["1d60d1c72199688a25cfb19fbc56ff5bffa6d4f2601ba389238441e8e2e1a77f", "c25acd7da8bf9ce92940a9af12cb5fde264928402944bf2350336eb9f2f096e5"], ["22f4b03a2683f19eb23b2e7d3dfa4989feff43932c107cde5dbc4aaf7749fc32", "c25acd7da8bf9ce92940a9af12cb5fde264928402944bf2350336eb9f2f096e5"], ["68fb90869a2b378fe55c85942bfef2521c14d7390b03af98af78d2b9e4e7a30f", "c25acd7da8bf9ce92940a9af12cb5fde264928402944bf2350336eb9f2f096e5"], ["0b97241fd507bc89d23f26891b198232271adb2c8bfc9b1f6586ad9cfb4ad184", "c25acd7da8bf9ce92940a9af12cb5fde264928402944bf2350336eb9f2f096e5"], ["8adde9c0cf11b199d28043b0357ce9479a9c8c43f0f7ea8991b68506cffbc531", "a16d9152d154749e345a05cdb9f0cb7ff9117a1a4e6e1cf3589e2fb17d249f4a"], ["8adde9c0cf11b199d28043b0357ce9479a9c8c43f0f7ea8991b68506cffbc531", "66acda4ab41f35c8697b848b45a40ead88c69d77a382e484bfcf091d544956a3"], ["8adde9c0cf11b199d28043b0357ce9479a9c8c43f0f7ea8991b68506cffbc531", "c25acd7da8bf9ce92940a9af12cb5fde264928402944bf2350336eb9f2f096e5"], ["", ""], ["", ""], ["", ""]]"###;

pub const CIRCUIT_TITLES: &str = r###"["i(@rf9[i]) 3 % too large", "i(@rf9[i]) the other way round", "the link 20 V too high", "the voltage of a switch 200 rows late", "one current zero for a hundredth of the run", "not a number in one place", "the fuse carries nothing from 50 ms after the switch opened", "the line voltage 8 % too high", "nothing changed", "a current with noise of a millionth", "the link with noise of a microvolt", "the fuse current with noise of a millionth"]"###;

pub const JUDGED: &str = r###"[[0, "checking x\nPASS  x\n", "", true, false, "checking x"], [1, "a\nFAIL: thing xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\n", "  FAIL  second\n", true, true, "FAIL: thing xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"], [2, "", "", true, true, ""], [1, "  only words  \nline two\n", "", true, true, "only words  "], [1, "\u00e9\u00e9\u00e9\u00e9\u00e9\u00e9\u00e9\u00e9\u00e9\u00e9\n   FAIL \u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\n", "", true, true, "FAIL \u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc\u00fc"], [2, "one\r\ntwo FAIL\r\n", "three\n", true, true, "two FAIL"], [1, "\n\n  \n", " \t", true, true, ""], [3, "a\nb\nc\nd\n", "e", false, false, ""], [0, "", "  stderr only FAIL  ", true, false, "stderr only FAIL"]]"###;

pub const TALLIES: &str = r###"[["schematic", [["a", true, true, "FAIL x"], ["b", true, false, "ok"], ["c", false, true, "FAIL y"], ["d", false, false, ""]], "  right a: FAIL x\n  WRONG b: passed\n  WRONG c: FAIL y\n  right d: passed\nschematic: missed 1 of 2, refused 1 of 2 sound ones, score 0.000\n", 1], ["board", [["one", true, true, "w"], ["two", false, false, "w"]], "  right one: w\n  right two: passed\nboard: missed 0 of 1, refused 0 of 1 sound ones, score 1.000\n", 0], ["circuit", [["x", true, false, ""], ["y", true, false, ""], ["z", false, true, "FAIL z"]], "  WRONG x: passed\n  WRONG y: passed\n  WRONG z: FAIL z\ncircuit: missed 2 of 2, refused 1 of 1 sound ones, score 0.000\n", 2], ["devices", [["p", true, true, "a"], ["q", true, true, "b"], ["r", true, false, ""], ["s", false, false, ""], ["t", false, false, ""], ["u", false, true, "c"]], "  right p: a\n  right q: b\n  WRONG r: passed\n  right s: passed\n  right t: passed\n  WRONG u: c\ndevices: missed 1 of 3, refused 1 of 3 sound ones, score 0.333\n", 1]]"###;

pub const SPOILED: &str = r###"{
  "about": "The cases that spoil the micro-inverter one thing at a time, to see whether the stations notice: tests/stations.py and its Rattle port spoil/ read them here. Each case has a title, whether it is faulty (1) or sound (0), and its edits. An edit of the device file sets fields of an object at a path, as Python's dict.update does (a field it has keeps its place; a new one goes at the end), sets fields of the items of a list whose field matches, or turns an object's fields round. An edit of the board picks an edit of board.jsonl (by part, by net and tool, or the straight tracks) and drops, moves, shortens, halves, splits or copies it, or adds a new one whose figures can be taken from another, or turns the copper round, or drops the last. An edit of the circuit picks a column of an answer of ngspice and changes it: scaled, added to, rolled by rows, set to 0 every so many rows, a NaN in the middle row, 0 after the switch opened, or noise. In a title, {column} is the column's name.",
  "sources": ["tests/stations.py"],
  "design": "devices/micro-inverter.json",
  "spoiled": "spoiled",
  "firmware": "firmware",
  "schematic": {
    "station": "schematic",
    "cases": [
      {"title": "a divider ten times too high for the controller", "faulty": 1, "edits": [{"set": ["parts", "R29"], "to": {"ohms": "80.6 kohm", "value": "80.6 kohm"}}]},
      {"title": "a driver with no supply on one side", "faulty": 1, "edits": [{"set": ["parts", "U1", "pins"], "to": {"VDDA": null}}]},
      {"title": "a driver that stands on the wrong half of the bridge", "faulty": 1, "edits": [{"set": ["parts", "U4", "pins"], "to": {"VSSA": "KB"}}]},
      {"title": "a resistor across the insulation", "faulty": 1, "edits": [{"set": ["parts"], "to": {"R99": {"type": "chip-1206", "pins": {"1": "GNDP", "2": "GNDM"}, "value": "1 Mohm", "ohms": "1 Mohm", "tolerance": "1 %"}}}]},
      {"title": "two outputs of the controller on one net", "faulty": 1, "edits": [{"set": ["parts", "U6", "pins"], "to": {"PA9": "IN1"}}]},
      {"title": "an input that nothing sets", "faulty": 1, "edits": [{"set": ["parts", "U6", "pins"], "to": {"PA11": null}}]},
      {"title": "a 50 V capacitor across the mains", "faulty": 1, "edits": [{"set": ["parts", "C24"], "to": {"type": "mlcc-50V"}}]},
      {"title": "a gate on the panel side driven from the mains side", "faulty": 1, "edits": [{"set": ["parts", "R3", "pins"], "to": {"1": "OAL"}}]},
      {"title": "the 100 V regulator fed from the mains side", "faulty": 1, "edits": [{"set": ["parts", "U2", "pins"], "to": {"IN": "LINK", "EN": "LINK"}}]},
      {"title": "a 100 V switch where 180 V comes", "faulty": 1, "edits": [{"set_where": ["types", "fet-200", "pins"], "field": "pin", "is": "2", "to": {"max": "100 V"}}]},
      {"title": "the regulator set to 1.3 V more than its feedback takes", "faulty": 1, "edits": [{"set": ["parts", "R7"], "to": {"ohms": "10 kohm", "value": "10 kohm"}}]},
      {"title": "an output diode of 600 V", "faulty": 1, "edits": [{"set_where": ["types", "diode-sic", "pins"], "field": "pin", "is": "2", "to": {"min": "-600 V"}}]},
      {"title": "the output diode the wrong way round", "faulty": 1, "edits": [{"set": ["parts", "D3", "pins"], "to": {"K": "SA1", "A": "LINK"}}]},
      {"title": "the controller on the 12 V supply", "faulty": 1, "edits": [{"set": ["parts", "U6", "pins"], "to": {"VDD": "M12", "VDDA": "M12"}}]},
      {"title": "a brighter or dimmer light", "faulty": 0, "edits": [{"set": ["parts", "R40"], "to": {"ohms": "2.2 kohm", "value": "2.2 kohm"}}]},
      {"title": "a weaker pull at a gate", "faulty": 0, "edits": [{"set": ["parts", "R5"], "to": {"ohms": "22 kohm", "value": "22 kohm"}}]},
      {"title": "one more capacitor on the supply", "faulty": 0, "edits": [{"set": ["parts"], "to": {"C99": {"type": "mlcc-50V", "pins": {"1": "M33", "2": "GNDM"}, "value": "100 nF"}}}]},
      {"title": "a divider that is true to 0.1 %", "faulty": 0, "edits": [{"set": ["parts", "R29"], "to": {"tolerance": "0.1 %"}}]},
      {"title": "a diode of 900 V", "faulty": 0, "edits": [{"set_where": ["types", "diode-sic", "pins"], "field": "pin", "is": "2", "to": {"min": "-900 V"}}]},
      {"title": "the parts in another order", "faulty": 0, "edits": [{"reverse": ["parts"]}]}
    ]
  },
  "board": {
    "station": "board-judge",
    "file": "board.jsonl",
    "copper": ["add_plate", "add_track", "add_via"],
    "track": "add_track",
    "plate": "add_plate",
    "place": "place_part",
    "straight": {"width": 0.25, "longer_than": 8},
    "cases": [
      {"title": "a track left out", "faulty": 1, "edit": {"drop": {"straight": "longest"}}},
      {"title": "a short track of a divider left out", "faulty": 1, "edit": {"drop": {"net": "VL", "tool": "add_track", "which": "first"}}},
      {"title": "a track that stops 2 mm early", "faulty": 1, "edit": {"shorten": {"straight": "first"}, "by": 2}},
      {"title": "a part moved by 1 mm", "faulty": 1, "edit": {"move": {"part": "R29"}, "by": {"x": 1}}},
      {"title": "a part not placed", "faulty": 1, "edit": {"drop": {"part": "C38"}}},
      {"title": "the mains on half the copper", "faulty": 1, "edit": {"halve": {"net": "LF", "tool": "add_plate", "which": "longest"}}},
      {"title": "a via in the copper that carries the link", "faulty": 1, "edit": {"add": "add_via", "args": {"net": "LINK", "x": {"of": {"part": "D3"}, "take": "x"}, "y": {"of": {"part": "D3"}, "take": "y", "plus": 1}, "size": 0.6, "drill": 0.3}}},
      {"title": "the panel side 4 mm from the mains, on the back", "faulty": 1, "edit": {"add": "add_track", "args": {"net": "GNDP", "side": "back", "width": 0.25, "x0": {"of": {"net": "GNDP", "tool": "add_track", "which": "longest"}, "take": "x0"}, "y0": {"of": {"net": "GNDP", "tool": "add_track", "which": "longest"}, "take": "y0"}, "x1": {"of": {"part": "D3"}, "take": "x"}, "y1": {"of": {"net": "GNDP", "tool": "add_track", "which": "longest"}, "take": "y0"}}}},
      {"title": "a short between two nets", "faulty": 1, "edit": {"add": "add_plate", "args": {"net": "M33", "side": "front", "x0": {"of": {"part": "D3"}, "take": "x", "plus": -1}, "x1": {"of": {"part": "D3"}, "take": "x", "plus": 1}, "y0": {"of": {"part": "D3"}, "take": "y", "plus": -1}, "y1": {"of": {"part": "D3"}, "take": "y", "plus": 1}}}},
      {"title": "copper at the very edge", "faulty": 1, "edit": {"add": "add_plate", "args": {"net": "PGND", "side": "back", "x0": 0.3, "x1": 2, "y0": 50, "y1": 52}}},
      {"title": "a loose piece of copper", "faulty": 1, "edit": {"add": "add_plate", "args": {"net": "PGND", "side": "back", "x0": 3, "x1": 4, "y0": 105, "y1": 106}}},
      {"title": "two parts in one place", "faulty": 1, "edit": {"move_to": {"part": "R40"}, "at": {"part": "R41"}, "fields": ["x", "y"]}},
      {"title": "the same track twice", "faulty": 0, "edit": {"copy": {"straight": "first"}}},
      {"title": "a track in two halves", "faulty": 0, "edit": {"split": {"straight": "longest"}}},
      {"title": "a plate inside another", "faulty": 0, "edit": {"add": "add_plate", "args": {"net": "LINK", "side": "front", "x0": {"of": {"part": "D3"}, "take": "x", "plus": -2}, "x1": {"of": {"part": "D3"}, "take": "x", "plus": 2}, "y0": {"of": {"part": "D3"}, "take": "y", "plus": 0.5}, "y1": {"of": {"part": "D3"}, "take": "y", "plus": 4.5}}}},
      {"title": "the copper in another order", "faulty": 0, "edit": {"reverse_copper": true}},
      {"title": "the last copper for the heat left out", "faulty": 0, "edit": {"drop_last": true}},
      {"title": "one part turned into itself, with the same place", "faulty": 0, "edit": {"copy": {"part": "R29"}}}
    ]
  },
  "circuit": {
    "station": "circuit-short",
    "folder": "circuit",
    "seed": 7,
    "time": "time",
    "currents": {"starts": "i(", "holds": "#branch", "every": 97},
    "opened": {"deck": "island.cir", "line": "Vopen", "word": 5},
    "cases": [
      {"title": "{column} 3 % too large", "faulty": 1, "file": "hard.raw", "column": {"largest_current": "hard.raw"}, "change": {"scale": 1.03}},
      {"title": "{column} the other way round", "faulty": 1, "file": "hard.raw", "column": {"largest_current": "hard.raw"}, "change": {"scale": -1}},
      {"title": "the link 20 V too high", "faulty": 1, "file": "hard.raw", "column": "v(link)", "change": {"add": 20}},
      {"title": "the voltage of a switch 200 rows late", "faulty": 1, "file": "hard.raw", "column": "v(sw1)", "change": {"roll": 200}},
      {"title": "one current zero for a hundredth of the run", "faulty": 1, "file": "hard.raw", "column": {"largest_current": "hard.raw"}, "change": {"zero_every": 100}},
      {"title": "not a number in one place", "faulty": 1, "file": "hard.raw", "column": "v(link)", "change": {"nan_at_middle": true}},
      {"title": "the fuse carries nothing from 50 ms after the switch opened", "faulty": 1, "file": "island.raw", "column": "i(@rf1[i])", "change": {"zero_after_open": 0.05}},
      {"title": "the line voltage 8 % too high", "faulty": 1, "file": "island.raw", "column": "v(l)", "change": {"scale": 1.08}},
      {"title": "nothing changed", "faulty": 0, "file": "hard.raw", "column": {"largest_current": "hard.raw"}, "change": {"scale": 1}},
      {"title": "a current with noise of a millionth", "faulty": 0, "file": "hard.raw", "column": {"largest_current": "hard.raw"}, "change": {"noise_times": 1e-6}},
      {"title": "the link with noise of a microvolt", "faulty": 0, "file": "hard.raw", "column": "v(link)", "change": {"noise_plus": 1e-6}},
      {"title": "the fuse current with noise of a millionth", "faulty": 0, "file": "island.raw", "column": "i(@rf1[i])", "change": {"noise_times": 1e-6}}
    ]
  },
  "devices": {
    "decks": "circuit-decks-short",
    "station": "circuit-short",
    "island": "worst-island.json",
    "cases": [
      {"title": "a clamp resistor ten times too large", "faulty": 1, "about": "The station passed this one until it also ran diodes that give nothing back: a slow diode empties the clamp.", "edits": [{"set": ["parts", "R1"], "to": {"ohms": "39 kohm", "value": "39 kohm"}}, {"set": ["parts", "R2"], "to": {"ohms": "39 kohm", "value": "39 kohm"}}]},
      {"title": "a transformer wound so that three times as much leaks", "faulty": 1, "edits": [{"set": ["stage"], "to": {"leak": ["5 %", "?", "design"]}}]},
      {"title": "a shunt of ten times the resistance", "faulty": 1, "edits": [{"set": ["parts", "R22"], "to": {"ohms": "200 mohm", "value": "200 mohm"}}]},
      {"title": "an output diode of 400 V", "faulty": 1, "edits": [{"set": ["types", "diode-sic", "model"], "to": {"most_volts": ["400 V", "K", "design"]}}]},
      {"title": "the output diode the wrong way round, which the schematic check misses", "faulty": 1, "edits": [{"set": ["parts", "D3", "pins"], "to": {"K": "SA1", "A": "LINK"}}]},
      {"title": "a core of half the section", "faulty": 1, "edits": [{"set": ["types", "flyback", "model"], "to": {"area": ["63.7 mm2", "K", "design"]}}, {"set": ["types", "flyback-sense", "model"], "to": {"area": ["63.7 mm2", "K", "design"]}}]},
      {"title": "a clamp resistor a tenth smaller", "faulty": 0, "edits": [{"set": ["parts", "R1"], "to": {"ohms": "3.6 kohm", "value": "3.6 kohm"}}, {"set": ["parts", "R2"], "to": {"ohms": "3.6 kohm", "value": "3.6 kohm"}}]},
      {"title": "a transformer of a fifth less inductance", "faulty": 0, "about": "We first took this for a fault. For the same power, less inductance means less flux, and no limit is broken.", "edits": [{"set": ["stage"], "to": {"magnetising": ["4.3 uH", "E", "design"]}}]},
      {"title": "a transformer that leaks a little less", "faulty": 0, "edits": [{"set": ["stage"], "to": {"leak": ["1.3 %", "?", "design"]}}]},
      {"title": "an output diode of 900 V", "faulty": 0, "edits": [{"set": ["types", "diode-sic", "model"], "to": {"most_volts": ["900 V", "K", "design"]}}]}
    ]
  }
}
"###;
