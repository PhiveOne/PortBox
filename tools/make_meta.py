"""Writes meta/meta.json: what PortBox knows about each machine's games.

Arcade (Neo Geo, CPS-1, CPS-2, CPS-3): set, title, year and maker of every set of those drivers, read from a MAME/Logiqx
dat (default: ../ARCADE 0.289.dat beside PortBox); genre and series are listed here per parent set (clones take their
parent's). Without the dat the arcade section already in meta.json is kept. NES, SNES, Genesis and PC Engine: the games
listed here, by title without the region (Genesis and PC Engine folders spell titles with dashes; src/meta.rs trims the
region words off).

    python tools/make_meta.py ["path/to/ARCADE.dat"]
"""
import json, os, re, sys, html

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, '..'))
DRIVERS = {'snk/neogeo.cpp': 'neogeo', 'capcom/cps1.cpp': 'cps1', 'capcom/cps1bl_5205.cpp': 'cps1',
           'capcom/cps1bl_pic.cpp': 'cps1', 'capcom/cps2.cpp': 'cps2', 'capcom/cps2comm.cpp': 'cps2',
           'capcom/cps3.cpp': 'cps3', 'capcom/cps3_a.cpp': 'cps3'}

NEOGEO_GENRE = {
    'Fighting': 'aodk aof aof2 aof3 breakers breakrev doubledr kabukikl fatfury1 fatfury2 fatfury3 fatfursp fightfev galaxyfg '
                'garou karnovr kizuna matrim ninjamas ragnagrd rotd rbff1 rbff2 rbffspec svc samsho samsho2 samsho3 samsho4 '
                'samsho5 samsh5sp savagere kof94 kof95 kof96 kof97 kof98 kof99 kof2000 kof2001 kof2002 kof2003 lastblad '
                'lastbld2 gowcaizr wakuwak7 wh1 wh2 wh2j whp kotm kotm2 legendos 3countb',
    "Shoot 'em Up": 'sonicwi2 sonicwi3 alpham2 androdun blazstar gpilots lresort pulstar zedblade viewpoin twinspri ironclad '
                    'lasthope ctomaday',
    'Run & Gun': 'mslug mslug2 mslug3 mslug4 mslug5 mslugx shocktro shocktr2 nam1975 cyberlip ncommand',
    "Beat 'em Up": 'burningf mutnat roboarmy sengoku sengoku2 sengoku3 ncombat superspy eightman crsword crswd2bl',
    'Platform': 'maglord bjourney spinmast tophuntr b2b',
    'Sports': '2020bb bstars bstars2 fbfrenzy goalx3 lbowling neocup98 turfmast pspikes2 socbrawl ssideki ssideki2 ssideki3 '
              'ssideki4 sdodgeb strhoop twsoc96 tpgolf wjammers pgoal flipshot',
    'Racing': 'overtop neodrift trally ridhero stakwin stakwin2',
    'Puzzle': 'ghostlop gururin joyjoy magdrop2 magdrop3 miexchng panicbom pbobblen pbobbl2n puzzledp puzzldpr popbounc '
              'zintrckb irrmaze',
    'Maze': 'diggerma neobombe neomrdo',
    'Quiz': 'marukodq quizdais quizkof quizdai2',
    'Mahjong': 'bakatono froman2b janshin mahretsu',
    'Board & Casino': 'minasan moshougi vliner',
}
NEOGEO_SERIES = {
    'Fatal Fury': 'fatfury1 fatfury2 fatfursp fatfury3 rbff1 rbffspec rbff2 garou',
    'The King of Fighters': 'kof94 kof95 kof96 kof97 kof98 kof99 kof2000 kof2001 kof2002 kof2003 quizkof',
    'Art of Fighting': 'aof aof2 aof3',
    'Samurai Shodown': 'samsho samsho2 samsho3 samsho4 samsho5 samsh5sp',
    'Metal Slug': 'mslug mslug2 mslugx mslug3 mslug4 mslug5',
    'World Heroes': 'wh1 wh2 wh2j whp',
    'Aero Fighters': 'sonicwi2 sonicwi3',
    'Super Sidekicks': 'ssideki ssideki2 ssideki3 ssideki4',
    'Baseball Stars': 'bstars bstars2',
    'Sengoku': 'sengoku sengoku2 sengoku3',
    'King of the Monsters': 'kotm kotm2',
    'Breakers': 'breakers breakrev',
    'The Last Blade': 'lastblad lastbld2',
    'Shock Troopers': 'shocktro shocktr2',
    'Puzzle Bobble': 'pbobblen pbobbl2n',
    'Puzzle De Pon!': 'puzzledp puzzldpr',
    'Magical Drop': 'magdrop2 magdrop3',
    'Stakes Winner': 'stakwin stakwin2',
    'Crossed Swords': 'crsword crswd2bl',
    'Quiz Daisousa Sen': 'quizdais quizdai2',
    'Bomberman': 'neobombe panicbom',
    "Fu'un": 'savagere kizuna',
    'Ninja Combat': 'ncombat ncommand',
    'Power Instinct': 'matrim',
    'Double Dragon': 'doubledr',
    'Karnov': 'karnovr',
    'Mr. Do!': 'neomrdo',
    'Far East of Eden': 'kabukikl',
    'SNK vs. Capcom': 'svc',
}
CPS_GENRE = {
    'Fighting': 'sf2 sf2ce sf2hf ssf2 ssf2t hsf2 sfa sfa2 sfa3 sfz2al sfzch xmcota msh xmvsf mshvsf mvsc dstlk nwarr vsav '
                'vhunt2 vsav2 sgemf cybots megaman megaman2 sfiii sfiii2 sfiii3 jojo jojoba redearth slammast mbombrd ringdest',
    "Beat 'em Up": 'ffight captcomm knights kod dino punisher wof wofch ddtod ddsom batcir avsp armwar',
    "Shoot 'em Up": '1941 1944 19xx cawing unsquad varth gigawing mmatrix progear dimahoo forgottn',
    'Run & Gun': 'mercs',
    'Platform': 'ghouls strider willow msword mtwins 3wonders nemo mpumpkin',
    'Action': 'dynwar ecofghtr',
    'Puzzle': 'spf2t pang3 mpang pzloop2 pnickj pokonyan gulunpa choko ganbare',
    'Quiz': 'cworld2j qad qndream qtono2j',
    'Sports': 'csclub',
    'Mahjong': 'jyangoku',
    'Compilation': 'cps1mult cps3boot',
}
CPS_SERIES = {
    'Street Fighter': 'sf2 sf2ce sf2hf ssf2 ssf2t hsf2 sfa sfa2 sfa3 sfz2al sfzch sfiii sfiii2 sfiii3',
    'Marvel': 'xmcota msh xmvsf mshvsf mvsc',
    'Darkstalkers': 'dstlk nwarr vsav vhunt2 vsav2',
    'Dungeons & Dragons': 'ddtod ddsom',
    'Final Fight': 'ffight',
    '19XX': '1941 1944 19xx',
    'Mega Man': 'megaman megaman2',
    'Saturday Night Slam Masters': 'slammast mbombrd ringdest',
    'Tenchi wo Kurau': 'dynwar wof wofch',
    'Ghosts \'n Goblins': 'ghouls',
    'JoJo\'s Bizarre Adventure': 'jojo jojoba',
    'Pang': 'pang3 mpang',
    'Puzz Loop': 'pzloop2',
    'Gem Fighter / Puzzle Fighter': 'sgemf spf2t',
    'Capcom Quiz': 'cworld2j qad qndream qtono2j',
    'Red Earth': 'redearth',
    'Strider': 'strider',
    'Takumi shooters': 'gigawing mmatrix',
    'Cave shooters': 'progear dimahoo',
}

# NES: title (as No-Intro names it, without region) -> year, developer, genre, series
NES = {
    'Akumajou Densetsu': (1989, 'Konami', 'Platform', 'Castlevania'),
    "Castlevania III - Dracula's Curse": (1989, 'Konami', 'Platform', 'Castlevania'),
    'Castlevania': (1986, 'Konami', 'Platform', 'Castlevania'),
    "Castlevania II - Simon's Quest": (1987, 'Konami', 'Action RPG', 'Castlevania'),
    'Battletoads': (1991, 'Rare', "Beat 'em Up", 'Battletoads'),
    'Blaster Master': (1988, 'Sunsoft', 'Action', 'Blaster Master'),
    'Contra': (1988, 'Konami', 'Run & Gun', 'Contra'),
    'Super C': (1990, 'Konami', 'Run & Gun', 'Contra'),
    'DuckTales': (1989, 'Capcom', 'Platform', 'DuckTales'),
    'Faxanadu': (1987, 'Hudson Soft', 'Action RPG', 'Dragon Slayer'),
    'Final Fantasy': (1987, 'Square', 'RPG', 'Final Fantasy'),
    'Gradius II': (1988, 'Konami', "Shoot 'em Up", 'Gradius'),
    'Gradius': (1986, 'Konami', "Shoot 'em Up", 'Gradius'),
    "Kirby's Adventure": (1993, 'HAL Laboratory', 'Platform', 'Kirby'),
    'Legend of Zelda, The': (1986, 'Nintendo', 'Action Adventure', 'The Legend of Zelda'),
    'Zelda II - The Adventure of Link': (1987, 'Nintendo', 'Action RPG', 'The Legend of Zelda'),
    'Mega Man': (1987, 'Capcom', 'Platform', 'Mega Man'),
    'Mega Man 2': (1988, 'Capcom', 'Platform', 'Mega Man'),
    'Mega Man 3': (1990, 'Capcom', 'Platform', 'Mega Man'),
    'Mega Man 4': (1991, 'Capcom', 'Platform', 'Mega Man'),
    'Mega Man 5': (1992, 'Capcom', 'Platform', 'Mega Man'),
    'Mega Man 6': (1993, 'Capcom', 'Platform', 'Mega Man'),
    "Mike Tyson's Punch-Out!!": (1987, 'Nintendo', 'Sports', 'Punch-Out!!'),
    'Punch-Out!!': (1990, 'Nintendo', 'Sports', 'Punch-Out!!'),
    'Ninja Gaiden': (1988, 'Tecmo', 'Platform', 'Ninja Gaiden'),
    'Ninja Gaiden II - The Dark Sword of Chaos': (1990, 'Tecmo', 'Platform', 'Ninja Gaiden'),
    'Ninja Gaiden III - The Ancient Ship of Doom': (1991, 'Tecmo', 'Platform', 'Ninja Gaiden'),
    'Super Mario Bros.': (1985, 'Nintendo', 'Platform', 'Super Mario'),
    'Super Mario Bros. 2': (1988, 'Nintendo', 'Platform', 'Super Mario'),
    'Super Mario Bros. 3': (1988, 'Nintendo', 'Platform', 'Super Mario'),
    'Metroid': (1986, 'Nintendo', 'Action Adventure', 'Metroid'),
    'Kid Icarus': (1986, 'Nintendo', 'Platform', 'Kid Icarus'),
    'Dragon Warrior': (1986, 'Chunsoft', 'RPG', 'Dragon Quest'),
    'Tetris': (1989, 'Nintendo', 'Puzzle', 'Tetris'),
    'Dr. Mario': (1990, 'Nintendo', 'Puzzle', 'Dr. Mario'),
    'Excitebike': (1984, 'Nintendo', 'Racing', 'Excite'),
    'Double Dragon': (1988, 'Technos Japan', "Beat 'em Up", 'Double Dragon'),
    'Double Dragon II - The Revenge': (1989, 'Technos Japan', "Beat 'em Up", 'Double Dragon'),
    'River City Ransom': (1989, 'Technos Japan', "Beat 'em Up", 'Kunio-kun'),
    'Teenage Mutant Ninja Turtles II - The Arcade Game': (1990, 'Konami', "Beat 'em Up", 'Teenage Mutant Ninja Turtles'),
    'Bionic Commando': (1988, 'Capcom', 'Platform', 'Bionic Commando'),
    'Little Nemo - The Dream Master': (1990, 'Capcom', 'Platform', ''),
    'Chip \'n Dale - Rescue Rangers': (1990, 'Capcom', 'Platform', ''),
    'Shatterhand': (1991, 'Natsume', 'Platform', ''),
    'Kirby\'s Dream Land': (1992, 'HAL Laboratory', 'Platform', 'Kirby'),
}

# SNES: title (folder name without the region parentheses) -> year, developer, genre, series. A blank field is one
# not worth guessing; the genre is what the "Group by" filter needs.
SNES = {
    'ActRaiser': (1990, 'Quintain', 'Action', 'ActRaiser'),
    'Aero Fighters': (1993, '', "Shoot 'em Up", 'Aero Fighters'),
    'Alcahest': (1993, 'HAL Laboratory', 'Action RPG', ''),
    'Area 88': ('', '', "Shoot 'em Up", ''),
    'BioMetal': (1993, 'Athena', "Shoot 'em Up", ''),
    'Contra Spirits': ('', '', 'Run & Gun', 'Contra'),
    'Darius Force': (1993, 'Taito', "Shoot 'em Up", 'Darius'),
    'Darius Twin': (1991, 'Taito', "Shoot 'em Up", 'Darius'),
    'F-Zero': (1990, 'Nintendo', 'Racing', 'F-Zero'),
    'Gradius III': (1991, 'Konami', "Shoot 'em Up", 'Gradius'),
    "Kirby's Dream Land 3": (1995, 'HAL Laboratory', 'Platform', 'Kirby'),
    'Legend of Zelda, The - A Link to the Past': (1991, 'Nintendo', 'Action Adventure', 'The Legend of Zelda'),
    'Ninja Gaiden Trilogy': (1995, '', 'Platform', 'Ninja Gaiden'),
    'Parodius': (1994, 'Konami', "Shoot 'em Up", 'Parodius'),
    'Phalanx - The Enforce Fighter A-144': (1991, '', "Shoot 'em Up", ''),
    'Pilotwings': (1990, 'Nintendo', 'Simulation', ''),
    "Pop'n TwinBee": (1993, 'Konami', "Shoot 'em Up", 'TwinBee'),
    'R-Type III - The Third Lightning': (1993, 'Irem', "Shoot 'em Up", 'R-Type'),
    'Raiden Densetsu': (1993, '', "Shoot 'em Up", 'Raiden'),
    'Secret of Mana': (1993, 'Square', 'Action RPG', 'Mana'),
    'Spriggan Powered': (1996, '', 'Run & Gun', ''),
    'Star Fox': (1993, 'Nintendo', 'Action', 'Star Fox'),
    'Super Aleste': (1992, 'Compile', "Shoot 'em Up", 'Aleste'),
    'Super Castlevania IV': (1991, 'Konami', 'Platform', 'Castlevania'),
    'Super E.D.F.': ('', '', 'Action', ''),
    "Super Ghouls 'N Ghosts": (1991, 'Capcom', 'Platform', "Ghosts 'n Ghosts"),
    'Super Mario Kart': (1992, 'Nintendo', 'Racing', 'Mario Kart'),
    'Super Mario RPG - Legend of the Seven Stars': (1996, 'Square', 'RPG', 'Super Mario'),
    'Super Mario World': (1990, 'Nintendo', 'Platform', 'Super Mario'),
    "Super Mario World 2 - Yoshi's Island": (1995, 'Nintendo', 'Platform', 'Super Mario'),
    'Super Metroid': (1994, 'Nintendo', 'Action Adventure', 'Metroid'),
    "Super Punch-Out!!": (1994, 'Nintendo', 'Sports', "Punch-Out!!"),
    'Super R-Type': (1991, '', "Shoot 'em Up", 'R-Type'),
    'Super SWIV': ('', '', "Shoot 'em Up", ''),
    'Teenage Mutant Ninja Turtles IV - Turtles in Time': (1991, 'Konami', "Beat 'em Up", 'Teenage Mutant Ninja Turtles'),
    'Thunder Spirits': ('', '', "Shoot 'em Up", ''),
    'Wild Guns': (1994, 'Natsume', 'Run & Gun', ''),
}

# Sega Genesis (segagenesisrecomp ports; folders spell the title with dashes and carry the region after it).
GENESIS = {
    'Aero Blasters': (1992, '', "Shoot 'em Up", 'Aero Fighters'),
    'Arcus Odyssey': (1991, 'Ancient', 'Action RPG', 'Arcus'),
    'Beyond Oasis': (1994, 'Ancient', 'Action Adventure', ''),
    'Gaiares': (1990, '', "Shoot 'em Up", ''),
    'Thunder Force III': (1990, 'Technosoft', "Shoot 'em Up", 'Thunder Force'),
    'Thunder Force IV': (1992, 'Technosoft', "Shoot 'em Up", 'Thunder Force'),
    'Vapor Trail': (1989, 'Comile', "Shoot 'em Up", ''),
}

# PC Engine (pcenginerecomp ports; same dash spelling as Genesis). Daimakai Mura: Capcom-licensed, (c) 1990 NEC
# Avenues per its title screen, a side-on action platformer.
PCE = {
    '1941 Counter Attack': ('', 'Hudson Soft', "Shoot 'em Up", ''),
    "Bonk's Adventure": (1989, 'Red Company', 'Platform', 'Bonk'),
    'Daimakai Mura': (1990, 'Capcom', 'Platform', ''),
}



def invert(table, label):
    out = {}
    for name, sets in table.items():
        for s in sets.split():
            if s in out:
                sys.exit(f'{label}: {s} is listed twice')
            out[s] = name
    return out


def main():
    dat = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, '..', 'ARCADE 0.289.dat')
    out = os.path.join(ROOT, 'meta', 'meta.json')
    arcade = {}
    if os.path.exists(dat):
        text = open(dat, encoding='utf-8').read()
        genre = {**invert(NEOGEO_GENRE, 'Neo Geo genre'), **invert(CPS_GENRE, 'CPS genre')}
        series = {**invert(NEOGEO_SERIES, 'Neo Geo series'), **invert(CPS_SERIES, 'CPS series')}
        pat = re.compile(r'<machine name="([^"]+)" sourcefile="([^"]+)"([^>]*)>\s*<description>([^<]*)</description>\s*'
                         r'<year>([^<]*)</year>\s*<manufacturer>([^<]*)</manufacturer>')
        for m in pat.finditer(text):
            machine = DRIVERS.get(m.group(2))
            if not machine:
                continue
            attrs = m.group(3)
            if 'isbios="yes"' in attrs:
                continue
            clone = re.search(r'cloneof="([^"]+)"', attrs)
            parent = clone.group(1) if clone else ''
            root = parent or m.group(1)
            e = {'title': html.unescape(m.group(4)), 'year': html.unescape(m.group(5)),
                 'developer': html.unescape(m.group(6)), 'machine': machine}
            if parent:
                e['parent'] = parent
            if genre.get(root):
                e['genre'] = genre[root]
            if series.get(root):
                e['series'] = series[root]
            arcade[m.group(1)] = e
        missing = [s for s in genre if s not in arcade]
        if missing:
            print('genre listed for sets not in the dat:', ' '.join(missing))
    else:
        # No dat: the arcade section does not change often, so keep what meta.json already has.
        with open(out, encoding='utf-8') as f:
            arcade = json.load(f).get('arcade', {})
        print('no dat at', dat, '- keeping the arcade section already in meta.json')
    titles = lambda table: {t: {'year': y, 'developer': d, 'genre': g, 'series': s} for t, (y, d, g, s) in table.items()}
    with open(out, 'w', encoding='utf-8') as f:
        json.dump({'arcade': arcade, 'nes': titles(NES), 'snes': titles(SNES),
                   'genesis': titles(GENESIS), 'pce': titles(PCE)}, f, ensure_ascii=False,
                  separators=(',', ':'), sort_keys=True)
    counts = {}
    for e in arcade.values():
        counts[e['machine']] = counts.get(e['machine'], 0) + 1
    print(counts, len(NES), 'NES,', len(SNES), 'SNES,', len(GENESIS), 'Genesis,', len(PCE), 'PC Engine ->', out)


if __name__ == '__main__':
    main()
