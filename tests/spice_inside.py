"""Runs inside the container that has ngspice: solves one deck and writes every saved vector to a binary file."""
import ctypes, sys

deck, answer = sys.argv[1], sys.argv[2]
lib = ctypes.CDLL('libngspice.so.0')
SEND = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_void_p)
EXIT = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_int, ctypes.c_bool, ctypes.c_bool, ctypes.c_int, ctypes.c_void_p)
said = []

def send(text, ident, user):
    said.append(text.decode(errors='replace'))
    return 0

def stat(text, ident, user):
    return 0

def leave(status, unload, quit_, ident, user):
    return 0

keep = SEND(send), SEND(stat), EXIT(leave)
lib.ngSpice_Init(*keep, None, None, None, None)
for command in ('set filetype=binary', f'source {deck}', 'run', f'write {answer}'):
    lib.ngSpice_Command(command.encode())
for line in said:
    if any(word in line.lower() for word in ('error', 'too small', 'aborted', 'singular', 'warning')):
        print(line)
