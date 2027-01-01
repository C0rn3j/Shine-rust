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


def operand(p, depth=0):
    if not p:
        return None
    if depth > 12:
        raise ValueError("recursive C2 operand")
    kind = read(p + 8, 1)
    key = [kind, read(p + 10, 2)]
    if kind in (5, 6):
        return key + [read(p + 32), read(p + 36), read(p + 16, 1), read(p + 17, 1),
                      operand(read(p + 40), depth+1), operand(read(p + 44), depth+1)]
    if kind == 7:
        return key + [read(p + 24), read(p + 28)]
    if kind == 9:
        return key + [read(read(p + 20), 10)]
    return key + [read(p + (24 if kind == 1 else 20))]


def operands(p):
    result = []
    while p:
        if len(result) > 1024:
            raise ValueError("invalid C2 operand list")
        result.append(operand(p))
        p = read(p)
    return result


def snapshot(label, anchor, phase=None):
    """Freeze the live stream before the first comparison, including moved labels."""
    ptr = anchor
    while read(ptr + 12) and ptr != head:
        ptr = read(ptr + 12)
    chain = []
    seen = set()
    while ptr and ptr != end:
        if ptr in seen:
            raise ValueError("cyclic tuple snapshot")
        seen.add(ptr)
        ids.setdefault(ptr, len(ids))
        chain.append(ptr)
        ptr = read(ptr)
    rows = []
    orders = {}
    for ptr in chain:
        kind = read(ptr + 8, 1)
        row = dict(id=num(ptr), kind=kind, op=read(ptr+4), typ=read(ptr+10, 2))
        if phase and kind == 26:
            orders[num(ptr)] = [j for j, _ in refs(ptr)]
            sym = read(ptr+24)
            cls = read(sym+48, 1)
            if read(sym+62, 1) & 1 or (cls in (0, 5, 6, 7, 12) and
                                        (not cls or read(0x107ac34c))):
                row["fixed"] = True
        if phase and kind == 17 and read(ptr+9, 1) & 8:
            row["fixed"] = True
        flags = read(ptr+9, 1)
        if phase and flags & 4:
            row["paired"] = True
        if not flags & 1:
            row["emits"] = False
        if kind in (14, 17):
            row["cond"] = read(ptr+32)
        if kind == 17 and read(ptr+24) and read(read(ptr+24)+8, 1) == 4:
            target = read(read(read(ptr+24)+20)+50)
            if target:
                row["target"] = ids.get(target, -target)
        if 12 <= kind <= 18 and row["op"] != 0x1bc:
            row["src"] = operands(read(ptr+24))
            if kind != 17:
                row["dst"] = operands(read(ptr+28))
        rows.append(row)
    if phase:
        emit("phase", phase=phase, orders=orders, stream=rows)
    else:
        emit("snapshot", label=num(label), order=[j for j, _ in refs(label)], stream=rows)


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


def early_snapshot(stage, provenance=None):
    """Local indices only: lowering recycles nodes and rebuilds the CFG."""
    cfg = read(reg("ecx") + 8)
    ptr = read(read(cfg) + 28)
    stop = read(read(cfg + 4) + 32)
    index = {}
    while ptr and ptr != stop:
        if ptr in index:
            raise ValueError("cycle in early tuple stream")
        index[ptr] = len(index)
        ptr = read(ptr)
    if len(index) < minimum and (provenance is None or stage == "before_lowering"):
        return False
    if ptr != stop:
        raise ValueError("incomplete early tuple stream")
    rows = []
    branches = {}
    literals = {}
    for ptr in index:
        kind = read(ptr+8, 1)
        target = None
        if kind == 17:
            if provenance is not None:
                # Discard stale pointers when a tuple disappears or changes opcode.
                op = read(ptr+4)
                previous = provenance.get(ptr)
                if previous and (previous["op"], op) in ((0x185, 15), (0x186, 16)):
                    provenance[ptr] = dict(previous, lowered_from=previous["op"], op=op)
                elif not previous or previous["op"] != op:
                    provenance[ptr] = dict(op=op, stage=stage, index=index[ptr])
                branches[index[ptr]] = provenance[ptr]
            src = read(ptr+24)
            if src and read(src+8, 1) == 4:
                target = index.get(read(read(src+20)+50), -1)
        rows.append([kind, read(ptr+4), read(ptr+10, 2), target])
        if globopt and kind in (12, 14, 17):
            src = read(ptr+24)
            for _ in range(1025):
                if not src:
                    break
                if read(src+8, 1) == 9:
                    literals.setdefault(index[ptr], []).append(hex(read(read(src+20), 10)))
                src = read(src)
            else:
                raise ValueError("invalid source operand list")
    if globopt:
        if stage == "before_globopt":
            initial_ids.update((ptr, (i, rows[i][:2])) for ptr, i in index.items())
        emit("globopt", stage=stage, rows=rows, literals=literals,
             threaded=list(threaded) if stage == "after_globopt" else [])
    elif provenance is None:
        emit("early", stage=stage, rows=rows)
    else:
        for ptr in list(provenance):
            if ptr not in index or index[ptr] not in branches:
                del provenance[ptr]
        emit("allocation", stage=stage, rows=rows, branches=branches)
    return True


def allocation_hook(pc):
    global active_stage
    if pc == 0x10765b30:
        origins.clear()
        active_stage = "lower_to_global" if early_snapshot("before_lowering", origins) else None
    elif not active_stage:
        return
    elif pc == 0x10765bd2:
        early_snapshot("before_global", origins)
        active_stage = "global"
        hooks[1].enabled = False
        hooks[4].enabled = True
    elif pc == 0x10765be5:
        early_snapshot("before_local", origins)
        active_stage = "local_to_sweep"
        hooks[4].enabled = False
        hooks[1].enabled = True
    elif pc == 0x1070509d:
        # tuple_new_jmp_before returns the inserted node in EAX. The edge
        # splitter has saved five dwords in addition to the return address.
        sp = reg("esp")
        caller = read(sp)
        info = dict(op=16, stage=active_stage, caller=hex(caller))
        if caller in (0x10721fea, 0x10722045):
            info["split_caller"] = hex(read(sp+24))
        origins[reg("eax")] = info
    elif pc == 0x10725478:
        caller = read(reg("esp")+12)
        if caller == 0x10765c8b:
            early_snapshot("early_sweep", origins)
            active_stage = "early_cleanup"
        elif caller == 0x10765cce:
            early_snapshot("late_sweep", origins)
            active_stage = None


def global_hook(pc):
    if pc == 0x1070db83:
        # thread_jumps_at_block_end -> tuple_retarget(branch, label, 1).
        # Pointers can be recycled. Only report compatible pre-pass indices.
        if initial_ids:
            pair = []
            for ptr in (reg("ecx"), reg("edx")):
                i, original = initial_ids.get(ptr, (None, None))
                pair.append(i if original == [read(ptr+8, 1), read(ptr+4)] else None)
            threaded.append(pair)
        return
    stage = global_points[pc]
    if stage == "before_globopt":
        initial_ids.clear()
        threaded.clear()
    early_snapshot(stage)
    # Rotate the four hardware slots at driver call sites.
    if stage == "before_trees":
        hooks[0].enabled = False
        hooks[6].enabled = True
    elif stage == "after_globopt":
        hooks[6].enabled = hooks[1].enabled = False
        hooks[4].enabled = hooks[5].enabled = True
    elif stage == "before_lowering":
        hooks[4].enabled = hooks[5].enabled = False
        hooks[0].enabled = hooks[1].enabled = True


def bit_indices(bitset):
    chunk = read(bitset)
    while chunk:
        base, word = read(chunk), read(chunk + 8)
        while word:
            yield base + (word & -word).bit_length() - 1
            word &= word - 1
        chunk = read(chunk + 4)


def frame_snapshot():
    """SP4 pack_stack_slots epilogue, before the caller frees the slot bitsets."""
    sp = reg("esp")
    fn = read(sp + 0x20)
    cfg = read(fn + 8)
    ptr = read(read(cfg) + 28)
    tail = read(read(cfg + 4) + 32)
    seen = {}
    while ptr and ptr != tail:
        if ptr in seen:
            raise ValueError("cycle in frame tuple stream")
        seen[ptr] = len(seen)
        ptr = read(ptr)
    if len(seen) < minimum:
        return

    def name(fe):
        p = read(fe + 24) if fe else 0
        if p:
            return gdb.Value(p).cast(gdb.lookup_type("char").pointer()).string(errors="replace")
        return None

    objects = []
    indices = {}
    sym = read(0x1079f220)
    while sym:
        index, cls = read(sym + 56), read(sym + 4, 1)
        indices[sym] = index
        fe = read(sym) if cls in (4, 5) else 0
        home = read(fe + 12) if fe else read(sym + 40)
        interference = read(read(0x1079f204) + 4 * index)
        objects.append(dict(index=index, cls=cls, name=name(fe), size=read(sym + 32),
                            refs=read(sym + 52), offset=home if home < 2**31 else home - 2**32,
                            conflicts=list(bit_indices(interference))))
        sym = read(sym + 44)
    slots = []
    for i in range(read(0x1079f224)):
        slot = read(0x1079f228) + 20 * i
        slots.append(dict(size=read(slot + 8), refs=read(slot + 12),
                          members=list(bit_indices(read(slot)))))
    extra = {}
    if frame_refs:
        accesses = []
        for ptr, ordinal in seen.items():
            if not read(ptr + 9, 1) & 1:
                continue
            for side, field in (("src", 24), ("dst", 28)):
                op = read(ptr + field)
                while op:
                    kind = read(op + 8, 1)
                    sym = read(op + 20) if kind in (2, 3) else read(op + 32) if kind in (5, 6) else 0
                    storage = read(sym + 8) if sym else 0
                    if storage in indices:
                        accesses.append([indices[storage], ordinal, read(ptr + 16, 2), side])
                    op = read(op)
        extra["references"] = accesses
    emit("frame", function=name(read(fn)), tuples=len(seen), objects=objects, slots=slots, **extra,
         parameter_slots=read(0x1079f21c), fpo_or_aligned=bool(read(sp + 0x1c)))


def local_operand(p, depth=0):
    """Keep addressing modes and register IDs, without process-specific pointers."""
    if depth > 12:
        raise ValueError("recursive local register operand")
    kind = read(p + 8, 1)
    if kind == 1:
        sym = read(p + 24)
        return [{1: "reg", 2: "range"}.get(read(sym + 4, 1), "temp"), read(sym + 28)]
    if kind in (5, 6):
        return ["mem", read(p + 36), read(p + 16, 1) & 15,
                *[local_operand(q, depth+1) if (q := read(p + off)) else None for off in (40, 44)]]
    return [kind, read(p + 24)] if kind == 7 else [kind]


def local_operands(p):
    result = []
    while p:
        if len(result) > 1024:
            raise ValueError("invalid local register operand list")
        result.append(local_operand(p))
        p = read(p)
    return result


def register_stream(fn):
    ptr = read(read(read(fn + 8)) + 28)
    ids.clear()
    while ptr:
        if ptr in ids:
            raise ValueError("cycle in register allocation stream")
        ids[ptr] = len(ids)
        ptr = read(ptr)


def register_rows():
    return [[i, read(t + 16, 2), read(t + 4), local_operands(read(t + 24)), local_operands(read(t + 28))]
            for t, i in ids.items() if read(t + 9, 1) & 1]


def register_function(fn):
    name = read(read(fn) + 24)
    return gdb.Value(name).cast(gdb.lookup_type("char").pointer()).string(errors="replace") if name else None


def signed(value):
    return value if value < 2**31 else value - 2**32


def color_range(lr):
    prefs = []
    p = read(lr + 52)
    while p:
        prefs.append([read(read(p + 4) + 28), signed(read(p + 8))])
        p = read(p)
    allowed = read(lr + 32)
    return dict(ident=read(lr + 28), weight=signed(read(lr + 60)), refs=read(lr + 36),
                allowed=list(bit_indices(allowed)) if allowed else [], prefs=prefs)


def color_neighbour(ident):
    lr = read(0x1079d88c + 4*(ident & 1023))
    while lr and read(lr + 28) != ident:
        lr = read(lr + 44)
    if not lr:
        raise ValueError(f"unknown live range {ident}")
    return color_range(lr)


def fp_sources(t):
    p = read(t + 24)
    result = []
    while p:
        kind = read(p + 8, 1)
        sym = read(p + 20) if kind in (1, 2, 3) else 0
        result.append([kind, read(p + 12), read(sym + 4, 1) if sym else None, read(sym + 28) if sym else None])
        p = read(p)
    return result


def x87_hook(pc):
    """SP4 floating-point live range queues and fit decisions, before integer coloring."""
    global fp_pass, fp_input
    if pc == 0x10765b30:
        register_stream(reg("ecx"))
        fp_input = (reg("ecx"), [[i, read(t + 16, 2), read(t + 4), fp_sources(t)] for t, i in ids.items()
                                 if read(t + 8, 1) == 12 and read(t + 10, 2) & 0xf000 == 0x4000])
        return
    if pc == 0x1075d35d:
        if read(reg("esp")) == 0x1075c943:
            fn = reg("ecx")
            register_stream(fn)
            fp_pass = None
            if len(ids) >= minimum:
                if not fp_input or fp_input[0] != fn:
                    raise ValueError("missing pre-lowering stream for x87 allocation")
                fp_pass = dict(function=register_function(fn), before_lowering=fp_input[1],
                               input=register_rows(), rounds=[])
        if fp_pass is None:
            return
        lr = reg("edx")
        queue = []
        seen = set()
        while lr:
            if lr in seen:
                raise ValueError("cycle in x87 queue")
            seen.add(lr)
            queue.append(dict(ident=read(lr + 28), symbol=read(read(lr) + 28), priority=signed(read(lr + 12)),
                              tie=read(lr + 64), weight=signed(read(lr + 60))))
            lr = read(lr + 20)
        spared = read(reg("esp") + 4)
        fp_pass["rounds"].append(dict(queue=queue, spared=list(bit_indices(spared)) if spared else [],
                                      fits=[]))
    elif fp_pass is None:
        return
    elif pc == 0x1075c9db:
        fp_pass["rounds"][-1]["fits"].append([read(reg("ebp") + 28), bool(reg("eax"))])
    elif pc == 0x1075c975:
        register_stream(reg("edi"))
        emit("x87", **fp_pass, output=register_rows())
        fp_pass = None


def color_hook(pc):
    global color_pass, pending
    if pc == 0x10765bd2:
        fn = reg("ecx")
        register_stream(fn)
        color_pass = None
        if len(ids) >= minimum:
            color_pass = dict(function=register_function(fn), choices=[])
    elif color_pass is None:
        return
    elif pc == 0x1071afe6:
        lr, cls = reg("ecx"), reg("edx")
        order = []
        base = read(0x107a0a0c + 4*cls)
        for i in range(9):
            number = read(base + 4*i)
            if not number:
                break
            order.append(number)
        pending = dict(**color_range(lr), cls=cls, order=order,
                       neighbours=[color_neighbour(i) for i in bit_indices(read(reg("esp")))])
    elif pc == 0x10723551:
        if not pending or pending["ident"] != read(reg("ebx") + 28):
            raise ValueError("unexpected live range in global chooser")
        costs = [read(0x1079d868 + 4*i) for i in range(9)]
        pending.update(chosen=reg("edi"), costs=list(map(signed, costs)))
        color_pass["choices"].append(pending)
        pending = None
    elif pc == 0x1071ae3e:
        register_stream(reg("ecx"))
        emit("colors", **color_pass, tuples=len(ids), before_rewrite=register_rows())
        color_pass = None


def local_hook(pc):
    global local_pass, pending
    if pc == 0x10723b79:
        fn = reg("ebp")
        register_stream(fn)
        if len(ids) < minimum:
            return
        order = []
        for i in range(8):
            number = read(0x107adff4 + 4*i)
            if not number:
                break
            order.append(number)
        local_pass = dict(function=register_function(fn),
                          tuples=len(ids), order=order, speed=bool(read(0x107ac0b4)), choices=[])
        local_pass["input"] = register_rows()
        for i in range(1, 9):
            conflicts[i] = set(bit_indices(read(0x1079d6c8 + 4*i)))
        hooks[2].enabled = hooks[3].enabled = True
    elif local_pass is None:
        return
    elif pc == 0x10723b82:
        if pending:
            raise ValueError("missing local register binding")
        emit("local", **local_pass)
        local_pass = None
        hooks[2].enabled = hooks[3].enabled = False
    elif pc == 0x1072eb52:
        # select_local_register: copy and LEA preferences are now resolved.
        if pending:
            raise ValueError("nested local register selection")
        t, temp = reg("ebx"), reg("edi")
        ident, pref = read(temp + 28), read(temp + 44)
        pending = dict(ordinal=num(t), line=read(t + 16, 2), op=read(t + 4), temp=ident,
                       preferred=read(pref + 28) if pref else 0,
                       cursor=read(read(0x1079d710)),
                       busy=[i for i in range(1, 9) if read(0x1079d6ec + 4*i)],
                       conflicts=[i for i in range(1, 9) if ident in conflicts[i]])
    elif pc == 0x1072ee00 and pending:
        caller = read(reg("esp"))
        if caller not in (0x1072ebd5, 0x1072ec84, 0x1072edf8, 0x1072ed40, 0x1072ed1e, 0x1072eda5):
            return
        if read(reg("edx") + 28) != pending["temp"]:
            raise ValueError("wrong temporary at register bind")
        pending.update(chosen=reg("ecx"), next_cursor=read(read(0x1079d710)), caller=hex(caller))
        local_pass["choices"].append(pending)
        pending = None


class Hook(gdb.Breakpoint):
    def __init__(self, pc):
        self.pc = pc
        super().__init__(f"*{pc:#x}", gdb.BP_HARDWARE_BREAKPOINT, internal=True)

    def stop(self):
        global ids, watcher, current, head, end, captured
        if x87:
            x87_hook(self.pc)
            return False
        if colors:
            color_hook(self.pc)
            return False
        if local:
            local_hook(self.pc)
            return False
        if frame:
            frame_snapshot()
            return False
        if globopt:
            global_hook(self.pc)
            return False
        if allocation:
            allocation_hook(self.pc)
            return False
        if early:
            if self.pc == 0x10725478:
                stage = {0x10765c8b: "early_sweep", 0x10765cce: "late_sweep"}.get(read(reg("esp")+12))
            else:
                stage = early_points[self.pc]
            if stage:
                early_snapshot(stage)
            return False
        if self.pc == 0x10725478:
            # The same sweep also runs earlier, before physical lowering.
            if read(reg("esp")+12) != 0x10765cce:
                return False
            if read(reg("esp")) == 0x10725472:
                if ids:
                    if reuse:
                        emit("sweep")
                    else:
                        snapshot(None, head, "sweep")
                return False
        if self.pc in (0x10765cc9, 0x10725478):
            if watcher:
                watcher.enabled = False
            ids = {}
            cfg = read(reg("ecx") + 8)
            head = t = read(read(cfg) + 28)
            end = read(read(cfg + 4) + 32)
            while t and t != end:
                if t in ids:
                    raise ValueError("cycle in C2 tuples")
                ids[t] = len(ids)
                t = read(t)
            if len(ids) < minimum:
                ids = {}
                return False
            current = None
            # SP4 sets these after the jump sweeps for each function.
            emit("function", tuples=len(ids), esp_params=read(0x107ac384),
                 esp_locals=read(0x107ac388))
            if reuse:
                emit("sweep")
                return False
            if phases:
                hooks[-1].enabled = True
                snapshot(None, head, "sweep")
                return False
            for ptr, index in ids.items():
                if read(ptr + 8, 1) == 26:
                    jumps = refs(ptr)
                    if len(jumps) >= 2:
                        emit("initial", label=index, refs=jumps)
                if index == watch:
                    watcher = Predecessor(ptr)
        elif not ids:
            return False
        elif reuse:
            if self.pc == 0x1072f3a4:
                # After the optional paired-instruction skip. EDI can be
                # scratch here; the original comparison is saved on stack.
                cmp = read(reg("esp")+16)
                other = reg("esi")
                emit("compare", branch=num(reg("ebp")), compare=num(cmp), op=read(cmp+4),
                     other=num(other), other_op=read(other+4))
            elif self.pc == 0x1072f47d:
                emit("reuse", branch=num(reg("ecx")), other=num(reg("esi")), label=num(reg("edx")))
            elif self.pc == 0x10765cdc:
                emit("end")
                ids = {}
        elif self.pc == 0x10727899:
            caller = read(reg("esp")+64)
            register = {0x1073067a: "ebp", 0x10726e03: "esi"}.get(caller)
            if register:
                ptr = reg(register)
                if phases:
                    # The mover can size a fresh clone before the end snapshot.
                    ids.setdefault(ptr, len(ids))
                emit("length", id=num(ptr), length=reg("eax"))
        elif phases:
            snapshot(None, head, "layout" if self.pc == 0x10765cdc else "end")
            if self.pc == 0x10765ced:
                hooks[-1].enabled = False
                ids = {}
        elif self.pc == 0x1072f5a8:
            candidate, anchor = reg("ecx"), reg("edx")
            label = read(read(read(anchor + 24) + 20) + 50)
            key = (label, reg("edi"))
            if model >= 0 and num(label) == model and not captured:
                snapshot(label, anchor)
                captured = True
            if current != key:
                emit("order", label=num(label), mark=key[1], refs=refs(label))
                current = key
            emit("pair", candidate=num(candidate), anchor=num(anchor),
                 credits=[read(t + 18, 2) for t in (candidate, anchor)])
        elif self.pc == 0x1073067a:
            emit("length", id=num(reg("ebp")), length=reg("eax"))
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
model = int(os.environ["C2_MODEL"])
phases = os.environ.get("C2_PHASES") == "1"
early = os.environ.get("C2_EARLY") == "1"
allocation = os.environ.get("C2_ALLOCATION") == "1"
globopt = os.environ.get("C2_GLOBOPT") == "1"
reuse = os.environ.get("C2_REUSE") == "1"
frame = os.environ.get("C2_FRAME") == "1"
frame_refs = os.environ.get("C2_FRAME_REFS") == "1"
local = os.environ.get("C2_LOCAL") == "1"
colors = os.environ.get("C2_COLORS") == "1"
x87 = os.environ.get("C2_X87") == "1"
fp_pass = None
fp_input = None
color_pass = None
local_pass = pending = None
conflicts = {}
initial_ids = {}
threaded = []
origins = {}
active_stage = None
captured = False
ids = {}
watcher = current = None
# x86 allows four hardware breakpoints; watch mode needs one data slot.
points = [0x10765cc9, 0x1072f5a8, 0x107306c3, 0x1073070b]
early_points = {0x10765b30: "before_lowering", 0x10765bd2: "before_global_color",
                0x10765c99: "before_final_peepholes"}
global_points = {0x107659c4: "before_trees", 0x10765a0e: "before_globopt",
                 0x10765a1c: "after_globopt", 0x10765b30: "before_lowering",
                 0x10765ab5: "before_redundant", 0x10765ac3: "after_redundant"}
if x87:
    points = [0x10765b30, 0x1075d35d, 0x1075c9db, 0x1075c975]
elif colors:
    points = [0x10765bd2, 0x1071afe6, 0x10723551, 0x1071ae3e]
elif local:
    points = [0x10723b79, 0x10723b82, 0x1072eb52, 0x1072ee00]
elif frame:
    points = [0x1074450c, 0x107445f7]
elif reuse:
    points = [0x10725478, 0x1072f3a4, 0x1072f47d, 0x10765cdc]
elif globopt:
    points = [*global_points, 0x1070db83]
elif allocation:
    # Alternate the global and local entry hooks in one hardware slot.
    points = [0x10765b30, 0x10765bd2, 0x1070509d, 0x10725478, 0x10765be5]
elif early:
    points = [*early_points, 0x10725478]
elif phases:
    points = [0x10725478, 0x10765cdc, 0x10765ced, 0x10727899]
elif watch >= 0:
    points = [0x10765cc9, 0x10765cdc, 0x1072fddc]
elif model >= 0:
    points[2] = 0x1073067a
hooks = [Hook(pc) for pc in points]
if local:
    hooks[2].enabled = hooks[3].enabled = False
if globopt:
    hooks[4].enabled = hooks[5].enabled = hooks[6].enabled = False
if phases or allocation:
    hooks[-1].enabled = False
