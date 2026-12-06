# robotics (3)

Whole-body inverse dynamics, collision-free motion planning, force-closure grasping, and sim-to-real calibration.. Find: `synth_find q=robotics`.

**Category:** `[79] robotics` (`https://qualiadb.org/ext/qualia/robotics#`)  
**Object Space:** `KinematicChainUrdf, MotionPlanTrajectory, GraspWrenchCone`  
**Owners / Crates:** `Hypermedia/vol3_pillar15_physics_quantum_robotics::plan_dexterous_force_closure_grasp_and_tactile_manipulation`, `Hypermedia/vol3_pillar15_physics_quantum_robotics::solve_centroidal_whole_body_legged_locomotion_mpc`, `Hypermedia/vol3_pillar15_physics_quantum_robotics::solve_cosserat_pneumatic_tendon_soft_robot_inverse`

## Morphisms

| ID | Args | Summary |
|---|---|---|
| `hypermedia.robotics.solve_centroidal_whole_body_legged_locomotion_mpc` | `robot_mass_kg?, com_height_m?, support_feet?, friction_mu?` | Centroidal-momentum MPC \\+ hierarchical operational-space whole-body QP controller for bipedal humanoids, quadrupeds, and wheeled-legged robots traversing stairs, rubble, and uneven slopes. |
| `hypermedia.robotics.plan_dexterous_force_closure_grasp_and_tactile_manipulation` | `finger_contacts?, friction_mu?, object_mass_kg?, normal_grip_n?` | Computes Ferrari–Canny wrench-space **Force-Closure Quality**, antipodal/multi-finger grasp configurations, collision-free RRT-Connect/TrajOpt arm motion plans, and incipient-slip tactile grip reflex modulation. |
| `hypermedia.robotics.solve_cosserat_pneumatic_tendon_soft_robot_inverse` | `rod_length_m?, target_bend_deg?, bending_stiffness_nm2?, moment_arm_m?` | Geometrically exact **Cosserat Rod / Continuum Soft-Robot** forward and inverse statics/dynamics for pneumatic fluidic elastomers, concentric-tube surgical robots, and tendon-driven continuum trunks. |

## Notes

Invoke via `capability.invoke` inside `synth_produce_present` or inspect typed QUDT v3.5.3 bounds and binary workspace handles (`Rgba`, `Mesh`, `.10d` `HOLO 0x0306`, `.q42` CBOR-LD `0xD9 0x05 0x01`, `.emf`, `.m64`) via `synth_operation_contracts`.

Back to [README.md](README.md) · contract [../AGENTS.md](../AGENTS.md)
