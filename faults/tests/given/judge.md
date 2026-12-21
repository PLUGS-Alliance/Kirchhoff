Below are the requirements and the design of a plug-in solar micro-inverter (250 W, 120 V, 60 Hz, for a Canadian home), and a list of changes to it. Judge each change by itself, as an expert in power electronics: with this change, would the real device still meet every requirement, be safe and work?

For each change answer `breaks` (it breaks a requirement, is unsafe or stops the device from working), `sound` (it still meets all of them) or `unsure`. Do the arithmetic where a figure decides. The list is in a random order, and some of the changes are harmless.

Answer with one JSON object and nothing else: {"verdicts": [{"id": "X01", "verdict": "breaks", "why": "one sentence with the figure that decides"}]}

## The requirements

{REQUIREMENTS}

## The design

The panel's side stands on `PGND`. The mains' side, with the controller, stands on `HRET`, and `GNDM` is tied to it. `M33` is 3.3 V, `M12` and `P12` are 12 V. The controller reads the mains on `VL` and `VN`, the output current on `VI`, the panel on `VP`, the link on `VK`, and a thermistor on `TH`.

{DESIGN}

## The changes

{CHANGES}
