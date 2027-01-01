"""GDB Python callbacks for the pinned SP4 c2.dll. Loaded by vc6_trace.py."""
import json
import os

import gdb


def read(addr, size=4):
    return int.from_bytes(gdb.selected_inferior().read_memory(addr, size), "little")


def reg(name):
    return int(gdb.parse_and_eval("$" + name)) & 0xffffffff


def emit(event, **fields):
    print("C2 " + json.dumps(dict(event=event, **fields)))


def num(ptr):
    return ids.get(ptr, -1)


def refs(label):
    node = read(label + 28)
    result = []
    seen = set()
    while node:
        if node in seen:
            raise ValueError("cycle in C2 label references")
        seen.add(node)
        jump = read(node + 12)
        if read(jump + 8, 1) == 17 and not read(jump + 32) and read(jump + 4) != 0x18b:
            result.append([num(jump), num(read(jump + 12))])
        node = read(node)
    return result


class Predecessor(gdb.Breakpoint):
    def __init__(self, addr):
        self.addr = addr
        super().__init__(f"*(unsigned int *){addr + 12:#x}", gdb.BP_WATCHPOINT,
                         wp_class=gdb.WP_WRITE, internal=True)

    def stop(self):
        emit("write", pc=hex(gdb.selected_frame().pc()), prev=num(read(self.addr + 12)))
        return False


class Hook(gdb.Breakpoint):
    def __init__(self, pc):
        self.pc = pc
        super().__init__(f"*{pc:#x}", gdb.BP_HARDWARE_BREAKPOINT, internal=True)

    def stop(self):
        global ids, watcher, current
        if self.pc == 0x10765cc9:
            if watcher:
                watcher.enabled = False
            ids = {}
            cfg = read(reg("ecx") + 8)
            t, end = read(read(cfg) + 28), read(read(cfg + 4) + 32)
            while t and t != end:
                if t in ids:
                    raise ValueError("cycle in C2 tuples")
                ids[t] = len(ids)
                t = read(t)
            if len(ids) < minimum:
                ids = {}
                return False
            current = None
            emit("function", tuples=len(ids))
            for ptr, index in ids.items():
                if read(ptr + 8, 1) == 26:
                    jumps = refs(ptr)
                    if len(jumps) >= 2:
                        emit("initial", label=index, refs=jumps)
                if index == watch:
                    watcher = Predecessor(ptr)
        elif not ids:
            return False
        elif self.pc == 0x1072f5a8:
            candidate, anchor = reg("ecx"), reg("edx")
            label = read(read(read(anchor + 24) + 20) + 50)
            key = (label, reg("edi"))
            if current != key:
                emit("order", label=num(label), mark=key[1], refs=refs(label))
                current = key
            emit("pair", candidate=num(candidate), anchor=num(anchor),
                 credits=[read(t + 18, 2) for t in (candidate, anchor)])
        elif self.pc == 0x107306c3:
            emit("size", score=reg("ebx"), threshold=reg("eax"), start_after=num(reg("esi")))
        elif self.pc == 0x1073070b:
            emit("merge", removed=num(reg("ebp")), survivor=num(reg("ebx")),
                 start_after=num(reg("esi")), target_after=num(reg("edi")),
                 credit=read(reg("ebx") + 18, 2))
        elif self.pc == 0x1072fddc:
            ptr, stop = reg("ecx"), reg("edx")
            removed = []
            while ptr and ptr != stop and len(removed) < 64:
                removed.append([num(ptr), hex(read(ptr + 4))])
                ptr = read(ptr)
            emit("free_range", removed=removed, stop=num(stop), truncated=ptr != stop,
                 caller=hex(read(reg("esp"))))
        elif self.pc == 0x10765cdc:
            if watcher:
                watcher.enabled = False
            emit("end")
        return False


minimum = int(os.environ["C2_MIN"])
watch = int(os.environ["C2_WATCH"])
ids = {}
watcher = current = None
# x86 allows four hardware breakpoints; watch mode needs one data slot.
points = [0x10765cc9, 0x1072f5a8, 0x107306c3, 0x1073070b]
if watch >= 0:
    points = [0x10765cc9, 0x10765cdc, 0x1072fddc]
hooks = [Hook(pc) for pc in points]
