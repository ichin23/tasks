use iced::widget::{button, column, container, row, scrollable, text, text_input, Space};
use iced::{Alignment, Element, Length};
use routine_core::{BlockKind, Priority, Project, RecurringHabit, Task, TaskStatus, format_hhmm};

use crate::app::{Message, RoutineApp};
use crate::theme::neumorphic;
use crate::theme::{Palette, Radius, TypeScale};
use crate::views::priority_colors;
use crate::widgets::LinearProgress;
use crate::widgets::icons::{IconKind, icon};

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
                .font(TypeScale::sans_bold())
                .color(p.on_surface),
            text("Priorize entregas, quebre metas com IA e proteja seus treinos semanais")
                .size(TypeScale::BODY_SMALL)
                .color(p.on_surface_variant),
        ]
        .spacing(4),
        Space::new().width(Length::Fill),
        button(
            row![
                icon(IconKind::Plus, 16.0, p.on_secondary_container),
                text("Novo hábito")
                    .size(TypeScale::LABEL_LARGE)
                    .font(TypeScale::sans_medium()),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([10, 16])
        .style(neumorphic::tonal_button(p))
        .on_press(Message::ToggleHabitForm),
        button(
            row![
                icon(IconKind::Plus, 16.0, p.on_primary),
                text("Novo projeto")
                    .size(TypeScale::LABEL_LARGE)
                    .font(TypeScale::sans_semibold()),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([10, 18])
        .style(neumorphic::filled_button(p))
        .on_press(Message::ToggleProjectForm),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut content = column![header].spacing(22).width(Length::Fill);

    if app.project_form.expanded {
        content = content.push(view_new_project_form(app, p));
    }

    if app.habit_form.expanded {
        content = content.push(view_new_habit_form(app, p));
    }

    if let Some(ov) = &app.overview {
        // -------- Projects --------
        content = content.push(
            text(format!("Projetos ativos ({})", ov.projects.len()))
                .size(TypeScale::TITLE_MEDIUM)
                .font(TypeScale::sans_semibold())
                .color(p.on_surface),
        );

        if ov.projects.is_empty() {
            content = content.push(
                container(
                    text("Nenhum projeto criado ainda. Cadastre seu TCC ou peça ao agente.")
                        .size(TypeScale::BODY_MEDIUM)
                        .color(p.on_surface_variant),
                )
                .padding([20, 22])
                .width(Length::Fill)
                .style(neumorphic::neu_inset(p, Radius::LG_INCREASED)),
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

        // -------- Flexible Habits --------
        content = content.push(
            text(format!("Hábitos flexíveis ({})", ov.habits.len()))
                .size(TypeScale::TITLE_MEDIUM)
                .font(TypeScale::sans_semibold())
                .color(p.on_surface),
        );

        if ov.habits.is_empty() {
            content = content.push(
                container(
                    text("Adicione hábitos recorrentes sem horário travado, como Academia 4×/semana.")
                        .size(TypeScale::BODY_MEDIUM)
                        .color(p.on_surface_variant),
                )
                .padding([20, 22])
                .width(Length::Fill)
                .style(neumorphic::neu_inset(p, Radius::LG_INCREASED)),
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

    scrollable(
        container(content)
            .max_width(920.0)
            .padding(iced::Padding {
                top: 0.0,
                right: 12.0,
                bottom: 28.0,
                left: 0.0,
            }),
    )
    .height(Length::Fill)
    .width(Length::Fill)
    .into()
}

fn view_new_project_form<'a>(app: &'a RoutineApp, p: Palette) -> Element<'a, Message> {
    let selected = app.project_form.priority.unwrap_or(Priority::High);
    let mut prio_row = row![text("Prioridade")
        .size(TypeScale::LABEL_MEDIUM)
        .color(p.on_surface_variant)]
    .spacing(8)
    .align_y(Alignment::Center);

    for pr in ALL_PRIORITIES {
        prio_row = prio_row.push(
            button(
                text(format!("{} · {}", pr.as_u8(), pr.label_pt()))
                    .size(TypeScale::LABEL_SMALL)
                    .font(TypeScale::sans_medium()),
            )
            .padding([6, 12])
            .style(neumorphic::toggle_chip(p, pr == selected))
            .on_press(Message::ProjectPrioritySelected(pr)),
        );
    }

    container(
        column![
            text("Novo projeto")
                .size(TypeScale::TITLE_MEDIUM)
                .font(TypeScale::sans_semibold()),
            row![
                text_input("Nome do projeto (ex.: TCC)", &app.project_form.name)
                    .on_input(Message::ProjectNameChanged)
                    .padding(11)
                    .style(neumorphic::neu_text_input(p)),
                text_input("Descrição breve", &app.project_form.description)
                    .on_input(Message::ProjectDescChanged)
                    .padding(11)
                    .style(neumorphic::neu_text_input(p)),
            ]
            .spacing(10),
            prio_row,
            row![
                Space::new().width(Length::Fill),
                button(text("Cancelar").size(TypeScale::LABEL_LARGE))
                    .padding([9, 14])
                    .style(neumorphic::text_button(p, p.on_surface_variant))
                    .on_press(Message::ToggleProjectForm),
                button(
                    text("Criar projeto")
                        .size(TypeScale::LABEL_LARGE)
                        .font(TypeScale::sans_semibold()),
                )
                .padding([9, 18])
                .style(neumorphic::filled_button(p))
                .on_press(Message::SubmitProject),
            ]
            .spacing(8),
        ]
        .spacing(14),
    )
    .padding(22)
    .width(Length::Fill)
    .style(neumorphic::neu_surface(p, Radius::LG_INCREASED))
    .into()
}

fn view_new_habit_form<'a>(app: &'a RoutineApp, p: Palette) -> Element<'a, Message> {
    let mut prio_row = row![text("Prioridade")
        .size(TypeScale::LABEL_MEDIUM)
        .color(p.on_surface_variant)]
    .spacing(8)
    .align_y(Alignment::Center);

    for pr in ALL_PRIORITIES {
        prio_row = prio_row.push(
            button(
                text(format!("{} · {}", pr.as_u8(), pr.label_pt()))
                    .size(TypeScale::LABEL_SMALL)
                    .font(TypeScale::sans_medium()),
            )
            .padding([6, 12])
            .style(neumorphic::toggle_chip(p, pr == app.habit_form.priority))
            .on_press(Message::HabitPrioritySelected(pr)),
        );
    }

    container(
        column![
            text("Novo hábito flexível")
                .size(TypeScale::TITLE_MEDIUM)
                .font(TypeScale::sans_semibold()),
            row![
                text_input("Nome (ex.: Academia)", &app.habit_form.name)
                    .on_input(Message::HabitNameChanged)
                    .padding(11)
                    .style(neumorphic::neu_text_input(p)),
                text_input("Minutos", &app.habit_form.duration_minutes)
                    .on_input(Message::HabitDurationChanged)
                    .width(Length::Fixed(100.0))
                    .padding(11)
                    .style(neumorphic::neu_text_input(p)),
                text_input("Meta/sem", &app.habit_form.target_per_week)
                    .on_input(Message::HabitTargetChanged)
                    .width(Length::Fixed(95.0))
                    .padding(11)
                    .style(neumorphic::neu_text_input(p)),
                text_input("Piso", &app.habit_form.min_per_week)
                    .on_input(Message::HabitMinChanged)
                    .width(Length::Fixed(80.0))
                    .padding(11)
                    .style(neumorphic::neu_text_input(p)),
            ]
            .spacing(10),
            row![
                text("Janela permitida")
                    .size(TypeScale::LABEL_MEDIUM)
                    .color(p.on_surface_variant),
                text_input("06:00", &app.habit_form.allowed_start)
                    .on_input(Message::HabitStartChanged)
                    .width(Length::Fixed(86.0))
                    .padding(9)
                    .style(neumorphic::neu_text_input(p)),
                text("até")
                    .size(TypeScale::LABEL_MEDIUM)
                    .color(p.on_surface_variant),
                text_input("22:00", &app.habit_form.allowed_end)
                    .on_input(Message::HabitEndChanged)
                    .width(Length::Fixed(86.0))
                    .padding(9)
                    .style(neumorphic::neu_text_input(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            prio_row,
            row![
                Space::new().width(Length::Fill),
                button(text("Cancelar").size(TypeScale::LABEL_LARGE))
                    .padding([9, 14])
                    .style(neumorphic::text_button(p, p.on_surface_variant))
                    .on_press(Message::ToggleHabitForm),
                button(
                    text("Salvar hábito")
                        .size(TypeScale::LABEL_LARGE)
                        .font(TypeScale::sans_semibold()),
                )
                .padding([9, 18])
                .style(neumorphic::filled_button(p))
                .on_press(Message::SubmitHabit),
            ]
            .spacing(8),
        ]
        .spacing(14),
    )
    .padding(22)
    .width(Length::Fill)
    .style(neumorphic::neu_surface(p, Radius::LG_INCREASED))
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
    let ratio = if tasks.is_empty() {
        0.0
    } else {
        done_count as f32 / tasks.len() as f32
    };

    let mut prio_group = row![].spacing(4).align_y(Alignment::Center);
    for pr in ALL_PRIORITIES {
        prio_group = prio_group.push(
            button(
                text(format!("P{}", pr.as_u8()))
                    .size(TypeScale::LABEL_SMALL)
                    .font(TypeScale::mono_semibold()),
            )
            .padding([5, 9])
            .style(neumorphic::toggle_chip(p, pr == proj.priority))
            .on_press(Message::UpdateProjectPriority(proj.id, pr)),
        );
    }

    let mut col = column![
        row![
            column![
                row![
                    text(proj.name.as_str())
                        .size(TypeScale::TITLE_MEDIUM)
                        .font(TypeScale::sans_bold())
                        .color(p.on_surface),
                    container(
                        text(proj.priority.label_pt())
                            .size(TypeScale::LABEL_SMALL)
                            .font(TypeScale::sans_semibold()),
                    )
                    .padding([3, 10])
                    .style(neumorphic::pill_badge(pbg, pfg)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                text(if proj.description.is_empty() {
                    format!("{done_count} de {} etapas concluídas", tasks.len())
                } else {
                    format!(
                        "{}  ·  {done_count}/{} concluídas",
                        proj.description,
                        tasks.len()
                    )
                })
                .size(TypeScale::BODY_SMALL)
                .color(p.on_surface_variant),
            ]
            .spacing(4),
            Space::new().width(Length::Fill),
            prio_group,
        ]
        .spacing(12)
        .align_y(Alignment::Center),
        LinearProgress::view(ratio, p.surface_container_lowest, p.primary),
        row![
            button(
                row![
                    icon(IconKind::Sparkle, 15.0, p.on_secondary_container),
                    text("Quebrar com IA")
                        .size(TypeScale::LABEL_MEDIUM)
                        .font(TypeScale::sans_semibold()),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([7, 14])
            .style(neumorphic::tonal_button(p))
            .on_press(Message::BreakProjectWithAi(proj.name.clone())),
            button(
                row![
                    icon(IconKind::Plus, 15.0, p.primary),
                    text("Adicionar tarefa")
                        .size(TypeScale::LABEL_MEDIUM)
                        .font(TypeScale::sans_medium()),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([7, 12])
            .style(neumorphic::text_button(p, p.primary))
            .on_press(Message::OpenTaskForm(proj.id)),
        ]
        .spacing(8),
    ]
    .spacing(14);

    if app.task_form.project_id == Some(proj.id) {
        col = col.push(
            row![
                text_input("Título da nova tarefa", &app.task_form.title)
                    .on_input(Message::TaskTitleChanged)
                    .on_submit(Message::SubmitTask)
                    .padding(10)
                    .style(neumorphic::neu_text_input(p)),
                text_input("Min", &app.task_form.estimated_minutes)
                    .on_input(Message::TaskMinutesChanged)
                    .width(Length::Fixed(78.0))
                    .padding(10)
                    .style(neumorphic::neu_text_input(p)),
                button(
                    text("Salvar")
                        .size(TypeScale::LABEL_MEDIUM)
                        .font(TypeScale::sans_semibold()),
                )
                .padding([9, 14])
                .style(neumorphic::filled_button(p))
                .on_press(Message::SubmitTask),
                button(icon(IconKind::Close, 16.0, p.on_surface_variant))
                    .padding(8)
                    .style(neumorphic::icon_button(p, None))
                    .on_press(Message::CancelTaskForm),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }

    // Flat task list separated by 1px hairline dividers (no nested cards!)
    if !tasks.is_empty() {
        let mut task_list = column![].spacing(0).width(Length::Fill);
        for task in tasks {
            let done = task.status == TaskStatus::Done;
            let rem_label = if done {
                "concluída".to_string()
            } else {
                format!("{}m restantes", task.remaining_minutes)
            };

            let status_dot: Element<'a, Message> = if done {
                icon(IconKind::Check, 16.0, p.success)
            } else {
                container(Space::new().width(8).height(8))
                    .style(neumorphic::pill_badge(p.primary, p.primary))
                    .into()
            };

            let mut t_row = row![
                status_dot,
                text(task.title.as_str())
                    .size(TypeScale::BODY_MEDIUM)
                    .color(if done {
                        p.on_surface_variant
                    } else {
                        p.on_surface
                    }),
                Space::new().width(Length::Fill),
                text(rem_label)
                    .size(TypeScale::LABEL_SMALL)
                    .font(TypeScale::mono_regular())
                    .color(p.on_surface_variant),
            ]
            .spacing(12)
            .align_y(Alignment::Center);

            if !done {
                t_row = t_row.push(
                    button(
                        text("+30m")
                            .size(TypeScale::LABEL_SMALL)
                            .font(TypeScale::mono_semibold()),
                    )
                    .padding([5, 10])
                    .style(neumorphic::text_button(p, p.on_surface_variant))
                    .on_press(Message::DelayTask(task.id, 30)),
                );
            }

            task_list = task_list
                .push(
                    container(Space::new().height(1))
                        .width(Length::Fill)
                        .style(neumorphic::hairline_divider(p)),
                )
                .push(container(t_row).padding([10, 2]).width(Length::Fill));
        }
        col = col.push(task_list);
    }

    container(col)
        .padding(22)
        .width(Length::Fill)
        .style(neumorphic::tonal_card(p, Radius::LG_INCREASED))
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
        .map(|w| {
            format!(
                "{}–{}",
                format_hhmm(w.start_minute),
                format_hhmm(w.end_minute)
            )
        })
        .collect::<Vec<_>>()
        .join(", ");

    // Visual weekly target dots (filled for scheduled sessions up to target)
    let target = habit.target_per_week.max(1) as usize;
    let filled = scheduled_count.min(target);
    let mut dots = row![].spacing(6).align_y(Alignment::Center);
    for i in 0..target {
        let color = if i < filled {
            p.secondary
        } else {
            p.outline_variant
        };
        dots = dots.push(
            container(Space::new().width(10).height(10))
                .style(neumorphic::pill_badge(color, color)),
        );
    }

    container(
        row![
            column![
                text(habit.name.as_str())
                    .size(TypeScale::TITLE_MEDIUM)
                    .font(TypeScale::sans_bold())
                    .color(p.on_surface),
                text(format!(
                    "{} min indivisível  ·  piso crunch {}/sem  ·  {}",
                    habit.duration_minutes,
                    habit.min_per_week,
                    if windows.is_empty() {
                        "horário livre".to_string()
                    } else {
                        windows
                    }
                ))
                .size(TypeScale::BODY_SMALL)
                .color(p.on_surface_variant),
            ]
            .spacing(4),
            Space::new().width(Length::Fill),
            column![
                dots,
                text(format!("{scheduled_count} / {} na semana", habit.target_per_week))
                    .size(TypeScale::LABEL_SMALL)
                    .font(TypeScale::mono_regular())
                    .color(p.on_surface_variant),
            ]
            .align_x(Alignment::End)
            .spacing(6),
        ]
        .align_y(Alignment::Center)
        .spacing(16),
    )
    .padding(20)
    .width(Length::Fill)
    .style(neumorphic::tonal_card(p, Radius::LG_INCREASED))
    .into()
}
