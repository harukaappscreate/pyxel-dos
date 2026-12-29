#!/usr/bin/env python3
"""Build a bootable FAT16 hard-disk image: MS-DOS 4.00 + FastDoom + Freedoom.
Self-written MBR + FAT16 formatter. Boot sector code is the MS-DOS 4.00
boot sector from the supplied floppy image with BPB fields patched."""
import hashlib, os, struct, sys, zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SECTOR = 512
HEADS, SPT = 16, 63
TOTAL_SECTORS = 67 * HEADS * SPT          # 67 cylinders: more than 32 MB, so that a cluster can have 8 KB
PART_START = SPT                            # LBA 63
PART_SECTORS = TOTAL_SECTORS - PART_START
SPC = 16                                    # sectors per cluster (8 KB): MS-DOS walks along the clusters of a file, and the WAD is long
ROOT_ENTRIES = 512
RESERVED = 1
NFATS = 2

def fat_sectors():
    fatsz = 1
    while True:
        data = PART_SECTORS - RESERVED - NFATS * fatsz - ROOT_ENTRIES * 32 // SECTOR
        clusters = data // SPC
        need = ((clusters + 2) * 2 + SECTOR - 1) // SECTOR
        if need <= fatsz:
            return fatsz, clusters
        fatsz = need

FATSZ, CLUSTERS = fat_sectors()
ROOT_SECTORS = ROOT_ENTRIES * 32 // SECTOR
DATA_START = PART_START + RESERVED + NFATS * FATSZ + ROOT_SECTORS  # LBA

class Fat16:
    def __init__(self, img):
        self.img = img
        self.fat = [0] * (CLUSTERS + 2)
        self.fat[0] = 0xFF00 | 0xF8
        self.fat[1] = 0xFFFF
        self.next_cluster = 2
        self.root = []
    def cluster_lba(self, c):
        return DATA_START + (c - 2) * SPC
    def alloc(self, data: bytes) -> int:
        n = max(1, (len(data) + SPC * SECTOR - 1) // (SPC * SECTOR))
        first = self.next_cluster
        for i in range(n):
            c = self.next_cluster
            self.next_cluster += 1
            self.fat[c] = c + 1 if i < n - 1 else 0xFFFF
            chunk = data[i * SPC * SECTOR:(i + 1) * SPC * SECTOR]
            off = self.cluster_lba(c) * SECTOR
            self.img[off:off + len(chunk)] = chunk
        return first
    def entry(self, name, ext, attr, cluster, size):
        e = bytearray(32)
        e[0:8] = name.encode().ljust(8, b' ')[:8]
        e[8:11] = ext.encode().ljust(3, b' ')[:3]
        e[11] = attr
        # date 2026-12-29, time 12:00
        struct.pack_into('<H', e, 22, (12 << 11))
        struct.pack_into('<H', e, 24, ((2026 - 1980) << 9) | (12 << 5) | 29)
        struct.pack_into('<H', e, 26, cluster)
        struct.pack_into('<I', e, 28, size)
        return bytes(e)
    def add_file(self, name, ext, data, attr=0x20):
        cluster = self.alloc(data) if data else 0
        self.root.append(self.entry(name, ext, attr, cluster, len(data)))
        return cluster
    def add_dir(self, name, files):
        # files: list of (name, ext, data)
        entries = []
        dir_cluster_placeholder = None
        # allocate file data first, then directory cluster
        file_entries = []
        for n, x, d in files:
            c = self.alloc(d) if d else 0
            file_entries.append(self.entry(n, x, 0x20, c, len(d)))
        dir_data = bytearray(SPC * SECTOR)
        # . and .. filled after knowing dir cluster: reserve via alloc of zeros then patch
        dir_cluster = self.alloc(bytes(dir_data))
        dot = self.entry('.', '', 0x10, dir_cluster, 0)
        dotdot = self.entry('..', '', 0x10, 0, 0)
        all_entries = [dot, dotdot] + file_entries
        blob = b''.join(all_entries)
        off = self.cluster_lba(dir_cluster) * SECTOR
        self.img[off:off + len(blob)] = blob
        self.root.append(self.entry(name, '', 0x10, dir_cluster, 0))
    def finish(self):
        # root directory
        root_off = (PART_START + RESERVED + NFATS * FATSZ) * SECTOR
        blob = b''.join(self.root)
        self.img[root_off:root_off + len(blob)] = blob
        # FATs
        fat_bytes = struct.pack('<%dH' % len(self.fat), *self.fat)
        fat_bytes = fat_bytes.ljust(FATSZ * SECTOR, b'\x00')
        for i in range(NFATS):
            off = (PART_START + RESERVED + i * FATSZ) * SECTOR
            self.img[off:off + len(fat_bytes)] = fat_bytes

def chs(lba):
    cyl = lba // (HEADS * SPT)
    rem = lba % (HEADS * SPT)
    head = rem // SPT
    sec = rem % SPT + 1
    return head, sec | ((cyl >> 2) & 0xC0), cyl & 0xFF

def mbr():
    code = bytes([
        0xFA,                         # cli
        0x31, 0xC0,                   # xor ax,ax
        0x8E, 0xD0,                   # mov ss,ax
        0xBC, 0x00, 0x7C,             # mov sp,7C00
        0x8E, 0xD8,                   # mov ds,ax
        0x8E, 0xC0,                   # mov es,ax
        0xBE, 0x00, 0x7C,             # mov si,7C00
        0xBF, 0x00, 0x06,             # mov di,0600
        0xB9, 0x00, 0x01,             # mov cx,0100
        0xFC,                         # cld
        0xF3, 0xA5,                   # rep movsw
        0xEA, 0x1D, 0x06, 0x00, 0x00, # jmp 0000:061D
        0xBE, 0xBE, 0x07,             # mov si,07BE (partition entry)
        0x80, 0x3C, 0x80,             # cmp byte [si],80
        0x75, 0xFE,                   # jne $
        0x8A, 0x74, 0x01,             # mov dh,[si+1]
        0x8A, 0x4C, 0x02,             # mov cl,[si+2]
        0x8A, 0x6C, 0x03,             # mov ch,[si+3]
        0xB2, 0x80,                   # mov dl,80
        0xB8, 0x01, 0x02,             # mov ax,0201
        0xBB, 0x00, 0x7C,             # mov bx,7C00
        0xCD, 0x13,                   # int 13
        0x72, 0xFE,                   # jc $
        0xEA, 0x00, 0x7C, 0x00, 0x00, # jmp 0000:7C00
    ])
    m = bytearray(SECTOR)
    m[:len(code)] = code
    # partition entry
    sh, ss, sc = chs(PART_START)
    eh, es, ec = chs(TOTAL_SECTORS - 1)
    entry = struct.pack('<B B B B B B B B I I',
                        0x80, sh, ss, sc, 0x06, eh, es, ec,
                        PART_START, PART_SECTORS)
    m[0x1BE:0x1BE + 16] = entry
    m[510] = 0x55; m[511] = 0xAA
    return bytes(m)

def boot_sector(floppy_img: bytes) -> bytes:
    bs = bytearray(floppy_img[:SECTOR])
    # patch BPB
    struct.pack_into('<H', bs, 11, SECTOR)      # bytes/sector
    bs[13] = SPC                                # sectors/cluster
    struct.pack_into('<H', bs, 14, RESERVED)
    bs[16] = NFATS
    struct.pack_into('<H', bs, 17, ROOT_ENTRIES)
    struct.pack_into('<H', bs, 19, 0)           # total16
    bs[21] = 0xF8                               # media
    struct.pack_into('<H', bs, 22, FATSZ)
    struct.pack_into('<H', bs, 24, SPT)
    struct.pack_into('<H', bs, 26, HEADS)
    struct.pack_into('<I', bs, 28, PART_START)  # hidden
    struct.pack_into('<I', bs, 32, PART_SECTORS)
    bs[36] = 0x80                               # drive number
    bs[37] = 0
    bs[38] = 0x29                               # ext boot sig
    struct.pack_into('<I', bs, 39, 0x20261229)
    bs[43:54] = b'PYXELDOS   '
    bs[54:62] = b'FAT16   '
    return bytes(bs)

# The three packages the disk is made of, and where they come from
PACKAGES = {
    'msdos4-boot-1440.img': ('https://github.com/tgies/MS-DOS/releases/download/4.0-c860389/msdos4-boot-1440.img',
                             '3b309217ff128b0ad6f621ada7e53fe012734e2afa93522713fe18585cec5adb'),
    'FastDoom_1.3.0.zip': ('https://github.com/viti95/FastDoom/releases/download/1.3.0/FastDoom_1.3.0.zip',
                           '4b805f3f712362d53797b3109ebf4651adb3bf28b903c91c4c477eba56121d6f'),
    'freedoom-0.13.0.zip': ('https://github.com/freedoom/freedoom/releases/download/v0.13.0/freedoom-0.13.0.zip',
                            '3f9b264f3e3ce503b4fb7f6bdcb1f419d93c7b546f4df3e874dd878db9688f59'),
}

def package(name):
    path = os.path.join(ROOT, 'assets', name)
    if not os.path.exists(path):
        sys.exit(f'{path} is missing. Get it from {PACKAGES[name][0]}')
    if hashlib.sha256(read(path)).hexdigest() != PACKAGES[name][1]:
        sys.exit(f'{path} is not the file this was tested with')
    return path

def from_floppy(img, name):
    """A file from the root folder of the MS-DOS boot floppy (FAT12)."""
    spc, reserved, fats, entries, fatsz = img[13], *struct.unpack_from('<HBH', img, 14), struct.unpack_from('<H', img, 22)[0]
    root = (reserved + fats * fatsz) * SECTOR
    for at in range(root, root + entries * 32, 32):
        if img[at:at + 11] != name.encode().ljust(11):
            continue
        c, size = struct.unpack_from('<HI', img, at + 26)
        out = b''
        while c < 0xFF8:
            begin = root + entries * 32 + (c - 2) * spc * SECTOR
            out += img[begin:begin + spc * SECTOR]
            pair = struct.unpack_from('<H', img, reserved * SECTOR + c * 3 // 2)[0]
            c = pair >> 4 if c & 1 else pair & 0xFFF
        return out[:size]
    sys.exit(f'{name} is not on the floppy')

def read(path):
    with open(path, 'rb') as f:
        return f.read()

def main(out_path):
    img = bytearray(TOTAL_SECTORS * SECTOR)
    img[0:SECTOR] = mbr()
    floppy = read(package('msdos4-boot-1440.img'))
    img[PART_START * SECTOR:(PART_START + 1) * SECTOR] = boot_sector(floppy)

    fat = Fat16(img)
    # IO.SYS must be first root entry and first cluster
    fat.add_file('IO', 'SYS', from_floppy(floppy, 'IO      SYS'), attr=0x07)
    fat.add_file('MSDOS', 'SYS', from_floppy(floppy, 'MSDOS   SYS'), attr=0x07)
    fat.add_file('COMMAND', 'COM', from_floppy(floppy, 'COMMAND COM'))
    fat.add_file('CONFIG', 'SYS',
                 b'FILES=30\r\nBUFFERS=20\r\nSHELL=C:\\COMMAND.COM /P /E:512\r\n')
    fat.add_file('AUTOEXEC', 'BAT',
                 b'@ECHO OFF\r\nCLS\r\nMOUSE\r\nPATH C:\\\r\nPROMPT $P$G\r\nSET BLASTER=A220 I7 D1 T3\r\nECHO MS-DOS 4.00 - type DOOM and press Enter\r\n')
    fat.add_file('DOOM', 'BAT', b'@ECHO OFF\r\nC:\r\nCD \\\r\nKEYS 1\r\nFDOOM13H %1 %2 %3 %4 %5\r\nKEYS 0\r\n')
    # DOS clears interrupt 33h when it starts. This puts it back to the mouse in the ROM of the emulator (int33 in bios.rs):
    # PUSH F000h / POP DS / MOV DX,1330h / MOV AX,2533h / INT 21h / RET
    fat.add_file('MOUSE', 'COM', bytes.fromhex('6800F0 1F BA3013 B83325 CD21 C3'))
    # KEYS 1 tells the emulator that a game runs that is played with W A S D, KEYS 0 that it is over:
    # MOV BL,[82h] / AND BX,1 / MOV AX,5058h / INT 33h / RET
    fat.add_file('KEYS', 'COM', bytes.fromhex('8A1E8200 83E301 B85850 CD33 C3'))
    # FastDoom config: sound effects by the Sound Blaster (3), music by the AdLib (2), FPS counter on
    fat.add_file('FDOOM', 'CFG',
                 b'snd_sfxdevice\t\t3\r\nsnd_musicdevice\t\t2\r\nsnd_channels\t\t8\r\n'
                 b'use_mouse\t\t1\r\nshowfps\t\t1\r\n')

    with zipfile.ZipFile(package('FastDoom_1.3.0.zip')) as z:
        fat.add_file('FDOOM13H', 'EXE', z.read('FDOOM13H.EXE'))
        fat.add_file('FREEDM1', 'TCF', z.read('FREEDM1.TCF'))
        fat.add_file('FONTH', 'WAD', z.read('FONTH.WAD'))
        data_files = [('PCSPK', 'BIN', z.read('DATA/PCSPK.BIN')),
                      ('ADLIBFX', 'BIN', z.read('DATA/ADLIBFX.BIN'))]
        texts = [('PROG', 'TXT', z.read('TEXT/PROG.TXT'))]          # what the game says, its questions too
        levels = [(n[7:-4].upper(), 'TXT', z.read(n)) for n in sorted(z.namelist()) if n.startswith('LEVELS/') and n.endswith('.txt')]
    with zipfile.ZipFile(package('freedoom-0.13.0.zip')) as z:
        fat.add_file('FREEDM1', 'WAD', z.read('freedoom-0.13.0/freedoom1.wad'))
    fat.add_dir('DATA', data_files)
    fat.add_dir('TEXT', texts)
    fat.add_dir('LEVELS', levels)
    fat.finish()

    with open(out_path, 'wb') as f:
        f.write(img)
    print(f'wrote {out_path}: {len(img)} bytes, FAT sectors={FATSZ}, clusters={CLUSTERS}, '
          f'next_cluster={fat.next_cluster}')

if __name__ == '__main__':
    main(sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, 'web/disk.img'))
