-- Concentrated edge cases for the formatter's safety nets.

--[[
    Block comment / banner. Must survive untouched.
    gs c toggle something
--]]

-- A long augmented item: StyLua would wrap it; the inliner must keep it one line.
sets.cure = {
    main = "Bunzi's Rod",
    legs = { name = "Vanya Slops", augments = { 'Healing magic skill +20', '"Cure" spellcasting time -7%', 'Magic dmg. taken -3' } },
    back = { name = "Nantosuelta's Cape", augments = { 'MP+60', 'Eva.+20 /Mag. Eva.+20', 'Mag. Evasion+10', '"Fast Cast"+10', 'Phys. dmg. taken-10%' } },
}

-- Item entry whose keys are out of canonical order, plus priority/bag.
sets.special = {
    head = { augments = { 'Path: A' }, bag = "wardrobe5", name = "Sakpata's Helm", priority = 2 },
    body = empty,
}

-- A set that uses every slot alias spelling.
sets.aliases = { sub = "X", ranged = "Y", ear2 = "Z", rring = "W", lring = "V" }

-- Statement-level item-entry definitions (Globals style). Inlining these must not
-- glue the following statement onto the same line.
gear.left_moonlight_ring = { bag = "wardrobe2", name = "Moonlight Ring", priority = 1 }
gear.right_moonlight_ring = { name = "Moonlight Ring", bag = "wardrobe4", priority = 2 }
gear.combat_cape = { name = "Cichol's Mantle", augments = { 'STR+20', 'Accuracy+20 Attack+20', 'STR+10', 'Weapon skill damage +10%', 'Phys. dmg. taken-10%' } }

-- NOT gear sets — must be left exactly as written (no reordering).
pacts = {}
pacts.cure = { ['Carbuncle'] = 'Healing Ruby', ['Garuda'] = 'Whispering Wind' }
local town_zones = S{ "Western Adoulin", "Eastern Adoulin" }

sets.misc = {
    feet = "Volte Boots", -- inline note that must stay attached to feet
    -- right_ring = "Stikini Ring +1",
}

function pet_midcast(spell)
    for _, member in ipairs(party) do
        if member.mp < 100 then
            return
        end
    end
end
