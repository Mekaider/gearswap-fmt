-- Synthetic GearSwap job file used as the default test corpus. Deliberately
-- messy: scrambled slot order, mixed quotes, aliased slot names, augmented items,
-- toggled (commented-out) gear, inline notes, item entries with bag/priority, and
-- imperative logic — so the formatter's reordering, inlining, comment-preservation,
-- and pass-through behaviours are all exercised on one round-trip.

function get_sets()
    mote_include_version = 2
    include('Mote-Include.lua')
end

function init_gear_sets()
    -------------------------------------------------------------------------------
    --  Weapon sets
    -------------------------------------------------------------------------------
    sets.weapons.Naegling = {main="Naegling", sub="Blurred Shield +1"}
    sets.weapons.Loxotic = {main={name="Loxotic Mace", augments={'Path: A',}}, sub="Ammurapi Shield"}

    -------------------------------------------------------------------------------
    --  Idle / Defense
    -------------------------------------------------------------------------------

    -- slots are intentionally out of order here
    sets.idle = {
        back={ name="Moonlight Cape", augments={'Eva.+20 /Mag. Eva.+20','Mag. Evasion+10',}},
        feet="Volte Boots",
        ammo="Staunch Tathlum +1",
        ear1="Tuisto Earring", -- swap to Eabani vs heavy magic
        head="Volte Cap",
        ring1={name="Chirich Ring +1", bag="wardrobe2"},
        body='Shamash Robe',
        waist="Carrier's Sash",
        ring2=gear.left_moonlight_ring,
        neck="Loricate Torque +1",
        -- legs="Carmine Cuisses +1",
    }

    sets.idle.Town = set_combine(sets.idle, {body="Councilor's Garb"})

    sets.engaged = {
        ammo="Coiste Bodhar",
        head={ name="Nyame Helm", augments={'Path: B',}},
        body={ name="Nyame Mail", augments={'Path: B',}},
        hands={ name="Nyame Gauntlets", augments={'Path: B',}},
        legs={ name="Nyame Flanchard", augments={'Path: B',}},
        feet={ name="Nyame Sollerets", augments={'Path: B',}},
        neck="Lissome Necklace",
        waist="Sailfi Belt +1",
        left_ear="Telos Earring",
        right_ear="Dedition Earring",
        left_ring="Chirich Ring +1",
        right_ring="Petrov Ring",
        back={ name="Cichol's Mantle", augments={'STR+20','Accuracy+20 Attack+20','STR+10','Weapon skill damage +10%','Phys. dmg. taken-10%',}},
    }
end

function job_precast(spell, action, spellMap, eventArgs)
    if spell.type == 'WeaponSkill' and player.tp < 1000 then
        eventArgs.cancel = true
        add_to_chat(123, 'Not enough TP.')
    end
end
