//! A meta de quadros: o que a Supernova decide depois de cada medição.

use rodaleve_core::{
    aim::{Step, Tune, next},
    fps::{Fps, Limit},
    games::{GameId, Level},
};

fn fps(average: f64, worst: f64, limit: Limit) -> Fps {
    Fps {
        average,
        worst,
        limit: Some(limit),
    }
}
fn tune(level: Level, cap: Option<u32>) -> Tune {
    Tune { level, cap }
}
fn hogwarts() -> GameId {
    GameId::Hogwarts
}

#[test]
fn a_busy_card_gets_fewer_pixels_in_proportion_to_what_is_missing() {
    let now = Some(Level::Light.into());
    let step = |average| {
        next(
            &hogwarts(),
            now,
            true,
            fps(average, average * 0.8, Limit::Gpu),
            60,
        )
    };
    assert_eq!(step(50.0), Step::Next(Level::Lighter.into()), "falta pouco");
    assert_eq!(
        step(30.0),
        Step::Next(Level::Lightest.into()),
        "falta muito"
    );
}

/// Desenhar menos pontos não ajuda quem está esperando o processador.
#[test]
fn a_busy_processor_goes_straight_to_what_relieves_it() {
    let step = |now: Option<Tune>| next(&hogwarts(), now, true, fps(40.0, 30.0, Limit::Cpu), 60);
    assert_eq!(
        step(Some(Level::Light.into())),
        Step::Next(Level::Lightest.into())
    );
    for level in [Level::Lightest, Level::Supernova] {
        assert_eq!(
            step(Some(level.into())),
            Step::Floor {
                limit: Some(Limit::Cpu)
            }
        );
    }
}

#[test]
fn each_game_has_its_own_floor() {
    let slow = fps(30.0, 25.0, Limit::Gpu);
    let floor = Step::Floor {
        limit: Some(Limit::Gpu),
    };
    let lightest = Some(Level::Lightest.into());
    assert_eq!(
        next(&hogwarts(), lightest, true, slow, 60),
        Step::Next(Level::Supernova.into())
    );
    assert_eq!(
        next(&hogwarts(), Some(Level::Supernova.into()), true, slow, 60),
        floor
    );
    // O GTA V já não tem nada abaixo de "O mais leve".
    assert_eq!(next(&GameId::FiveM, lightest, false, slow, 60), floor);
}

/// Com sobra, o limite troca um FPS que sobe e desce por um que fica parado.
#[test]
fn spare_power_becomes_steadiness() {
    let now = tune(Level::Lighter, None);
    let fast = fps(90.0, 55.0, Limit::Gpu);
    assert_eq!(
        next(&hogwarts(), Some(now), true, fast, 60),
        Step::Next(tune(Level::Lighter, Some(60)))
    );
    // O jogo não tem limite próprio: não há o que fazer, e a meta está batida.
    assert_eq!(
        next(&GameId::FiveM, Some(now), false, fast, 60),
        Step::Reached
    );
    // Limitado e firme: chegou.
    let capped = Some(tune(Level::Lighter, Some(60)));
    assert_eq!(
        next(&hogwarts(), capped, true, fps(59.8, 52.0, Limit::Cap), 60),
        Step::Reached
    );
}

#[test]
fn a_good_average_with_drops_is_not_enough() {
    let capped = Some(tune(Level::Lighter, Some(60)));
    let shaky = fps(60.0, 25.0, Limit::Gpu);
    assert_eq!(
        next(&hogwarts(), capped, true, shaky, 60),
        Step::Next(tune(Level::Lightest, Some(60)))
    );
}

#[test]
fn a_limit_below_the_goal_is_raised_when_the_game_lets() {
    let stuck = fps(30.0, 28.0, Limit::Cap);
    let now = Some(Level::Lighter.into());
    assert_eq!(
        next(&hogwarts(), now, true, stuck, 60),
        Step::Next(tune(Level::Lighter, Some(60)))
    );
    assert_eq!(next(&GameId::FiveM, now, false, stuck, 60), Step::Capped);
    // Já colocamos o limite na meta e algo de fora ainda segura.
    assert_eq!(
        next(
            &hogwarts(),
            Some(tune(Level::Lighter, Some(60))),
            true,
            stuck,
            60
        ),
        Step::Capped
    );
}

/// Sem o modo leve, a medição é a de antes: serve para indicar por onde começar.
#[test]
fn the_first_measure_points_to_a_level() {
    let step = |average, limit| {
        next(
            &GameId::FiveM,
            None,
            false,
            fps(average, average * 0.8, limit),
            60,
        )
    };
    assert_eq!(step(50.0, Limit::Gpu), Step::Next(Level::Light.into()));
    assert_eq!(step(30.0, Limit::Gpu), Step::Next(Level::Lighter.into()));
    assert_eq!(step(30.0, Limit::Cpu), Step::Next(Level::Lightest.into()));
    assert_eq!(step(80.0, Limit::Gpu), Step::Reached);
}

#[test]
fn without_knowing_who_holds_goes_one_step_at_a_time() {
    let unknown = Fps {
        average: 20.0,
        worst: 10.0,
        limit: None,
    };
    assert_eq!(
        next(&hogwarts(), Some(Level::Light.into()), true, unknown, 60),
        Step::Next(Level::Lighter.into())
    );
}

/// Quem aumenta a meta não pode ficar preso no limite da meta antiga.
#[test]
fn an_old_cap_follows_the_new_goal() {
    let capped = Some(tune(Level::Lighter, Some(60)));
    assert_eq!(
        next(&hogwarts(), capped, true, fps(50.0, 40.0, Limit::Gpu), 60),
        Step::Next(tune(Level::Lightest, Some(60)))
    );
    // Um limite só, no nível e na meta novos: não gasta uma medição só para trocar o limite.
    assert_eq!(
        next(&hogwarts(), capped, true, fps(55.0, 45.0, Limit::Gpu), 75),
        Step::Next(tune(Level::Lightest, Some(75)))
    );
}
