use iced::widget::{button, column, container, row, scrollable, text, text_input, Space};
use iced::{Alignment, Element, Length};
use routine_core::{BlockKind, Priority, Project, RecurringHabit, Task, TaskStatus, format_hhmm};

use crate::app::{Message, RoutineApp};
use crate::theme::neumorphic;
use crate::theme::{Palette, Radius, TypeScale};
use crate::views::priority_colors;

const ALL_PRIORITIES: [Priority; 5] = [
    Priority::Low,
    Priority::MediumLow,
    Priority::Medium,
    Priority::High,
    Priority::Critical,
];

pub fn view<'a>(app: &'a RoutineApp, p: Palette) -> Element<'a, Message> {
    let header = row![
        column![
            text("Projetos & Hábitos")
                .size(TypeScale::HEADLINE_MEDIUM)
                .font(TypeScale::medium_font())
                .color(p.on_surface),
            text("Ajuste prioridades (1–5), quebre entregas com IA e proteja seus hábitos flexíveis")
                .size(TypeScale::BODY_SMALL)
                .color(p.on_surface_variant),
        ]
        .spacing(2),
        Space::new().width(Length::Fill),
        button(
            text("+ Novo Hábito")
                .size(TypeScale::LABEL_LARGE)
                .font(TypeScale::medium_font())
        )
        .padding([10, 16])
        .style(neumorphic::tonal_button(p))
        .on_press(Message::ToggleHabitForm),
        button(
            text("+ Novo Projeto")
                .size(TypeScale::LABEL_LARGE)
                .font(TypeScale::bold_font())
        )
        .padding([10, 18])
        .style(neumorphic::primary_button(p))
        .on_press(Message::ToggleProjectForm),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut content = column![header].spacing(18).width(Length::Fill);

    if app.project_form.expanded {
        content = content.push(view_new_project_form(app, p));
    }

    if app.habit_form.expanded {
        content = content.push(view_new_habit_form(app, p));
    }

    if let Some(ov) = &app.overview {
        // -------- Projects section --------
        content = content.push(
            text(format!("Projetos ({})", ov.projects.len()))
                .size(TypeScale::TITLE_MEDIUM)
                .font(TypeScale::bold_font())
                .color(p.on_surface),
        );

        if ov.projects.is_empty() {
            content = content.push(
                container(
                    text("Nenhum projeto cadastrado ainda. Crie seu TCC ou peça ao Agente no painel lateral.")
                        .size(TypeScale::BODY_MEDIUM)
                        .color(p.on_surface_variant),
                )
                .padding(18)
                .width(Length::Fill)
                .style(neumorphic::neu_inset(p, Radius::LG)),
            );
        } else {
            for proj in &ov.projects {
                let tasks: Vec<&Task> = ov
                    .tasks
                    .iter()
                    .filter(|t| t.project_id == proj.id)
                    .collect();
                content = content.push(view_project_card(app, proj, &tasks, p));
            }
        }

        // -------- Recurring Habits section --------
        content = content.push(
            text(format!("Hábitos Flexíveis ({})", ov.habits.len()))
                .size(TypeScale::TITLE_MEDIUM)
                .font(TypeScale::bold_font())
                .color(p.on_surface),
        );

        if ov.habits.is_empty() {
            content = content.push(
                container(
                    text("Nenhum hábito recorrente (ex.: Academia 4x/semana). Clique em '+ Novo Hábito' ou peça ao Agente.")
                        .size(TypeScale::BODY_MEDIUM)
                        .color(p.on_surface_variant),
                )
                .padding(18)
                .width(Length::Fill)
                .style(neumorphic::neu_inset(p, Radius::LG)),
            );
        } else {
            for habit in &ov.habits {
                let scheduled_count = ov
                    .blocks
                    .iter()
                    .filter(|b| b.kind == BlockKind::Habit && b.ref_id == Some(habit.id))
                    .count();
                content = content.push(view_habit_card(habit, scheduled_count, p));
            }
        }
    }

    scrollable(content.padding(iced::Padding {
        top: 0.0,
        right: 6.0,
        bottom: 20.0,
        left: 0.0,
    }))
        .height(Length::Fill)
        .width(Length::Fill)
        .into()
}

fn view_new_project_form<'a>(app: &'a RoutineApp, p: Palette) -> Element<'a, Message> {
    let selected = app.project_form.priority.unwrap_or(Priority::High);
    let mut prio_row = row![text("Prioridade:")
        .size(TypeScale::LABEL_MEDIUM)
        .color(p.on_surface_variant)]
    .spacing(8)
    .align_y(Alignment::Center);

    for pr in ALL_PRIORITIES {
        prio_row = prio_row.push(
            button(text(format!("{} {}", pr.as_u8(), pr.label_pt())).size(TypeScale::LABEL_SMALL))
                .padding([6, 10])
                .style(neumorphic::chip_button(p, pr == selected))
                .on_press(Message::ProjectPrioritySelected(pr)),
        );
    }

    container(
        column![
            text("Novo Projeto")
                .size(TypeScale::TITLE_MEDIUM)
                .font(TypeScale::bold_font()),
            row![
                text_input("Nome (ex.: TCC — Monografia)", &app.project_form.name)
                    .on_input(Message::ProjectNameChanged)
                    .padding(10)
                    .style(neumorphic::neu_text_input(p)),
                text_input("Descrição breve", &app.project_form.description)
                    .on_input(Message::ProjectDescChanged)
                    .padding(10)
                    .style(neumorphic::neu_text_input(p)),
            ]
            .spacing(10),
            prio_row,
            row![
                button(
                    text("Criar Projeto")
                        .size(TypeScale::LABEL_LARGE)
                        .font(TypeScale::bold_font())
                )
                .padding([8, 16])
                .style(neumorphic::primary_button(p))
                .on_press(Message::SubmitProject),
                button(text("Cancelar").size(TypeScale::LABEL_LARGE))
                    .padding([8, 14])
                    .style(neumorphic::tonal_button(p))
                    .on_press(Message::ToggleProjectForm),
            ]
            .spacing(10),
        ]
        .spacing(12),
    )
    .padding(18)
    .width(Length::Fill)
    .style(neumorphic::neu_card_high(p))
    .into()
}

fn view_new_habit_form<'a>(app: &'a RoutineApp, p: Palette) -> Element<'a, Message> {
    let mut prio_row = row![text("Prioridade:")
        .size(TypeScale::LABEL_MEDIUM)
        .color(p.on_surface_variant)]
    .spacing(8)
    .align_y(Alignment::Center);

    for pr in ALL_PRIORITIES {
        prio_row = prio_row.push(
            button(text(format!("{} {}", pr.as_u8(), pr.label_pt())).size(TypeScale::LABEL_SMALL))
                .padding([6, 10])
                .style(neumorphic::chip_button(p, pr == app.habit_form.priority))
                .on_press(Message::HabitPrioritySelected(pr)),
        );
    }

    container(
        column![
            text("Novo Hábito Flexível (ex.: Academia)")
                .size(TypeScale::TITLE_MEDIUM)
                .font(TypeScale::bold_font()),
            row![
                text_input("Nome (ex.: Academia)", &app.habit_form.name)
                    .on_input(Message::HabitNameChanged)
                    .padding(10)
                    .style(neumorphic::neu_text_input(p)),
                text_input("Duração (min)", &app.habit_form.duration_minutes)
                    .on_input(Message::HabitDurationChanged)
                    .width(Length::Fixed(120.0))
                    .padding(10)
                    .style(neumorphic::neu_text_input(p)),
                text_input("Meta/sem", &app.habit_form.target_per_week)
                    .on_input(Message::HabitTargetChanged)
                    .width(Length::Fixed(95.0))
                    .padding(10)
                    .style(neumorphic::neu_text_input(p)),
                text_input("Piso crunch", &app.habit_form.min_per_week)
                    .on_input(Message::HabitMinChanged)
                    .width(Length::Fixed(105.0))
                    .padding(10)
                    .style(neumorphic::neu_text_input(p)),
            ]
            .spacing(10),
            row![
                text("Janela permitida:")
                    .size(TypeScale::LABEL_MEDIUM)
                    .color(p.on_surface_variant),
                text_input("06:00", &app.habit_form.allowed_start)
                    .on_input(Message::HabitStartChanged)
                    .width(Length::Fixed(90.0))
                    .padding(8)
                    .style(neumorphic::neu_text_input(p)),
                text("até")
                    .size(TypeScale::LABEL_MEDIUM)
                    .color(p.on_surface_variant),
                text_input("22:00", &app.habit_form.allowed_end)
                    .on_input(Message::HabitEndChanged)
                    .width(Length::Fixed(90.0))
                    .padding(8)
                    .style(neumorphic::neu_text_input(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            prio_row,
            row![
                button(
                    text("Salvar Hábito")
                        .size(TypeScale::LABEL_LARGE)
                        .font(TypeScale::bold_font())
                )
                .padding([8, 16])
                .style(neumorphic::primary_button(p))
                .on_press(Message::SubmitHabit),
                button(text("Cancelar").size(TypeScale::LABEL_LARGE))
                    .padding([8, 14])
                    .style(neumorphic::tonal_button(p))
                    .on_press(Message::ToggleHabitForm),
            ]
            .spacing(10),
        ]
        .spacing(12),
    )
    .padding(18)
    .width(Length::Fill)
    .style(neumorphic::neu_card_high(p))
    .into()
}

fn view_project_card<'a>(
    app: &'a RoutineApp,
    proj: &'a Project,
    tasks: &[&'a Task],
    p: Palette,
) -> Element<'a, Message> {
    let (pbg, pfg) = priority_colors(proj.priority, p);
    let done_count = tasks
        .iter()
        .filter(|t| t.status == TaskStatus::Done)
        .count();

    let mut prio_chips = row![].spacing(4).align_y(Alignment::Center);
    for pr in ALL_PRIORITIES {
        prio_chips = prio_chips.push(
            button(
                text(format!("P{}", pr.as_u8()))
                    .size(TypeScale::LABEL_SMALL)
                    .font(TypeScale::bold_font()),
            )
            .padding([4, 8])
            .style(neumorphic::chip_button(p, pr == proj.priority))
            .on_press(Message::UpdateProjectPriority(proj.id, pr)),
        );
    }

    let mut col = column![
        row![
            column![
                row![
                    text(proj.name.as_str())
                        .size(TypeScale::TITLE_MEDIUM)
                        .font(TypeScale::bold_font())
                        .color(p.on_surface),
                    container(
                        text(format!("P{} • {}", proj.priority.as_u8(), proj.priority.label_pt()))
                            .size(TypeScale::LABEL_SMALL)
                            .font(TypeScale::bold_font())
                    )
                    .padding([3, 9])
                    .style(neumorphic::pill_badge(pbg, pfg)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                text(if proj.description.is_empty() {
                    format!("{done_count}/{} tarefas concluídas", tasks.len())
                } else {
                    format!(
                        "{}  •  {done_count}/{} tarefas",
                        proj.description,
                        tasks.len()
                    )
                })
                .size(TypeScale::BODY_SMALL)
                .color(p.on_surface_variant),
            ]
            .spacing(4),
            Space::new().width(Length::Fill),
            prio_chips,
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        row![
            button(
                text("Quebrar com IA")
                    .size(TypeScale::LABEL_MEDIUM)
                    .font(TypeScale::bold_font())
            )
            .padding([7, 14])
            .style(neumorphic::tertiary_button(p))
            .on_press(Message::BreakProjectWithAi(proj.name.clone())),
            button(text("+ Tarefa").size(TypeScale::LABEL_MEDIUM))
                .padding([7, 14])
                .style(neumorphic::tonal_button(p))
                .on_press(Message::OpenTaskForm(proj.id)),
        ]
        .spacing(8),
    ]
    .spacing(12);

    // Inline new task form for this project
    if app.task_form.project_id == Some(proj.id) {
        col = col.push(
            container(
                row![
                    text_input("Título da tarefa", &app.task_form.title)
                        .on_input(Message::TaskTitleChanged)
                        .padding(8)
                        .style(neumorphic::neu_text_input(p)),
                    text_input("Min", &app.task_form.estimated_minutes)
                        .on_input(Message::TaskMinutesChanged)
                        .width(Length::Fixed(80.0))
                        .padding(8)
                        .style(neumorphic::neu_text_input(p)),
                    button(text("Adicionar").size(TypeScale::LABEL_MEDIUM))
                        .padding([8, 14])
                        .style(neumorphic::primary_button(p))
                        .on_press(Message::SubmitTask),
                    button(text("X").size(TypeScale::LABEL_MEDIUM))
                        .padding([8, 10])
                        .style(neumorphic::tonal_button(p))
                        .on_press(Message::CancelTaskForm),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding(10)
            .width(Length::Fill)
            .style(neumorphic::neu_inset(
                p,
                Radius::optical_inner(Radius::LG_INCREASED, 10.0),
            )),
        );
    }

    // Tasks list
    for task in tasks {
        let done = task.status == TaskStatus::Done;
        let rem_label = if done {
            "Concluída".to_string()
        } else {
            format!(
                "restam {}m / est {}m",
                task.remaining_minutes, task.estimated_minutes
            )
        };

        let mut task_row = row![
            text(if done { "✓" } else { "•" })
                .size(TypeScale::BODY_MEDIUM)
                .color(if done { p.success } else { p.primary }),
            text(task.title.as_str())
                .size(TypeScale::BODY_MEDIUM)
                .color(if done { p.on_surface_variant } else { p.on_surface }),
            Space::new().width(Length::Fill),
            text(rem_label)
                .size(TypeScale::LABEL_SMALL)
                .font(TypeScale::mono_font())
                .color(p.on_surface_variant),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        if !done {
            task_row = task_row.push(
                button(text("+30m").size(TypeScale::LABEL_SMALL))
                    .padding([4, 9])
                    .style(neumorphic::tonal_button(p))
                    .on_press(Message::DelayTask(task.id, 30)),
            );
        }

        col = col.push(
            container(task_row)
                .padding([8, 12])
                .width(Length::Fill)
                .style(neumorphic::neu_inset(
                    p,
                    Radius::optical_inner(Radius::LG_INCREASED, 10.0),
                )),
        );
    }

    container(col)
        .padding(18)
        .width(Length::Fill)
        .style(neumorphic::neu_card(p))
        .into()
}

fn view_habit_card<'a>(
    habit: &'a RecurringHabit,
    scheduled_count: usize,
    p: Palette,
) -> Element<'a, Message> {
    let windows = habit
        .allowed_windows
        .iter()
        .map(|w| format!("{}–{}", format_hhmm(w.start_minute), format_hhmm(w.end_minute)))
        .collect::<Vec<_>>()
        .join(", ");

    let (pbg, pfg) = priority_colors(habit.priority, p);

    container(
        row![
            column![
                row![
                    text(habit.name.as_str())
                        .size(TypeScale::TITLE_MEDIUM)
                        .font(TypeScale::bold_font())
                        .color(p.on_surface),
                    container(
                        text(format!("P{} • {}", habit.priority.as_u8(), habit.priority.label_pt()))
                            .size(TypeScale::LABEL_SMALL)
                            .font(TypeScale::bold_font())
                    )
                    .padding([3, 9])
                    .style(neumorphic::pill_badge(pbg, pfg)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                text(format!(
                    "{} min indivisível • Meta {}/sem (piso crunch {}/sem) • Janela: {}",
                    habit.duration_minutes,
                    habit.target_per_week,
                    habit.min_per_week,
                    if windows.is_empty() { "Livre".to_string() } else { windows }
                ))
                .size(TypeScale::BODY_SMALL)
                .color(p.on_surface_variant),
            ]
            .spacing(4),
            Space::new().width(Length::Fill),
            container(
                text(format!("{scheduled_count} agendados no horizonte"))
                    .size(TypeScale::LABEL_MEDIUM)
                    .font(TypeScale::mono_font())
            )
            .padding([6, 12])
            .style(neumorphic::pill_badge(
                p.secondary_container,
                p.on_secondary_container
            )),
        ]
        .align_y(Alignment::Center)
        .spacing(12),
    )
    .padding(18)
    .width(Length::Fill)
    .style(neumorphic::neu_card(p))
    .into()
}
