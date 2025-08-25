use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use std::f64::consts::PI;

#[derive(Default, Clone, Copy, Debug)]
struct FVector {
    x: f64,
    y: f64,
    z: f64,
}

#[derive(Default, Clone, Copy, Debug)]
struct PlayerEntry {
    location: FVector,
    rotation: FVector,
    camera_manager: usize,
    controller: usize,
}


mod double_buffer;
use double_buffer::DoubleBuffer;

fn main() {
    const MAX_PLAYERS: usize = 50000;
    const SIMULATION_DURATION: u64 = 10; // seconds
    
    let buffer = Arc::new(parking_lot::Mutex::new(DoubleBuffer::<PlayerEntry>::new(MAX_PLAYERS)));
    
    println!("Starting multithreaded player simulation...");
    println!("Players: {}, Duration: {}s", MAX_PLAYERS, SIMULATION_DURATION);
    
    // Writer thread - Game loop updating player positions
    let writer_buffer = Arc::clone(&buffer);
    let writer_handle = thread::spawn(move || {
        let start_time = Instant::now();
        let mut frame = 0;
        
        
        while start_time.elapsed().as_secs() < SIMULATION_DURATION {
            let elapsed_secs = start_time.elapsed().as_secs_f64();
            
            {
                let mut buffer_guard = writer_buffer.lock();
                buffer_guard.write_batch_resize(50000,|players| {
                    for (i, player) in players.iter_mut().enumerate() {
                        // Generate movement based on player index and time
                        let phase_x = (i as f64) * 0.1 + elapsed_secs;
                        let phase_y = (i as f64) * 0.15 + elapsed_secs * 0.8;
                        let phase_z = (i as f64) * 0.05 + elapsed_secs * 0.3;
                        
                        // Update location with circular/sine movement patterns
                        player.location.x = 10.0 * phase_x.sin() + (i % 10) as f64 * 5.0;
                        player.location.y = 8.0 * phase_y.cos() + (i / 10) as f64 * 3.0;
                        player.location.z = 2.0 + 1.5 * phase_z.sin();
                        
                        // Update rotation
                        player.rotation.x = (elapsed_secs * 0.5 + i as f64 * 0.1) % (2.0 * PI);
                        player.rotation.y = (elapsed_secs * 1.2 + i as f64 * 0.2) % (2.0 * PI);
                        player.rotation.z = (elapsed_secs * 0.3 + i as f64 * 0.05) % (2.0 * PI);
                        
                        // Update camera manager and controller periodically
                        if frame % 100 == 0 {
                            player.camera_manager = (i * 2 + frame / 100) % 1000;
                        }
                        player.controller = i * 3 + 1000;
                    }
                });
            }
            
            frame += 1;
        }
        
        println!("Writer completed {} frames", frame);
        println!("Writer average rate: {:.1} Hz", frame as f64 / SIMULATION_DURATION as f64);
    });
    
    // Reader thread 1 - Physics system
    let physics_buffer = Arc::clone(&buffer);
    let physics_handle = thread::spawn(move || {
        let start_time = Instant::now();
        let mut reads = 0;
        let mut total_active = 0;
        
        while start_time.elapsed().as_secs() < SIMULATION_DURATION {
            let active_players = {
                let buffer_guard = physics_buffer.lock();
                let players = buffer_guard.read();
                
                players.iter()
                    .filter(|p| p.location.x.abs() > 0.1 || p.location.y.abs() > 0.1 || p.location.z.abs() > 2.5)
                    .count()
            };
            
            total_active += active_players;
            reads += 1;
            
            // Physics runs at ~120 Hz
            thread::sleep(Duration::from_millis(8));
        }
        
        println!("Physics system: {} reads, avg active players: {}", 
                 reads, total_active / reads.max(1));
    });
    
    // Reader thread 2 - Rendering system
    let render_buffer = Arc::clone(&buffer);
    let render_handle = thread::spawn(move || {
        let start_time = Instant::now();
        let mut reads = 0;
        let mut camera_changes = 0;
        let mut last_cameras = vec![0usize; MAX_PLAYERS];
        
        while start_time.elapsed().as_secs() < SIMULATION_DURATION {
            {
                let buffer_guard = render_buffer.lock();
                let players = buffer_guard.read();
                
                for (i, player) in players.iter().enumerate() {
                    if i < last_cameras.len() && last_cameras[i] != player.camera_manager {
                        camera_changes += 1;
                        last_cameras[i] = player.camera_manager;
                    }
                }
            }
            
            reads += 1;
            
            // Rendering runs at ~60 Hz
            thread::sleep(Duration::from_millis(16));
        }
        
        println!("Render system: {} reads, {} camera changes detected", 
                 reads, camera_changes);
    });
    
    // Reader thread 3 - Network/AI system
    let network_buffer = Arc::clone(&buffer);
    let network_handle = thread::spawn(move || {
        let start_time = Instant::now();
        let mut reads = 0;
        let mut proximity_events = 0;
        
        while start_time.elapsed().as_secs() < SIMULATION_DURATION {
            {
                let buffer_guard = network_buffer.lock();
                let players = buffer_guard.read();
                
                // Count players within certain distance of each other (simplified)
                let nearby_count = players.iter()
                    .filter(|p| p.location.x.abs() < 15.0 && p.location.y.abs() < 15.0)
                    .count();
                    
                if nearby_count > 50 {
                    proximity_events += 1;
                }
            }
            
            reads += 1;
            
            // Network/AI updates at ~30 Hz
            thread::sleep(Duration::from_millis(33));
        }
        
        println!("Network system: {} reads, {} proximity events", 
                 reads, proximity_events);
    });
    
    // Stats thread - periodically prints current state
    let stats_buffer = Arc::clone(&buffer);
    let stats_handle = thread::spawn(move || {
        let start_time = Instant::now();
        
        while start_time.elapsed().as_secs() < SIMULATION_DURATION {
            
            let elapsed = start_time.elapsed().as_secs();
            let buffer_guard = stats_buffer.lock();
            let players = buffer_guard.read();
            
            let avg_distance = players.iter()
                .take(10)
                .map(|p| (p.location.x * p.location.x + p.location.y * p.location.y + p.location.z * p.location.z).sqrt())
                .sum::<f64>() / 10.0;
            
            print!("{}s: avg distance of first 10 players: {:.2}\r", elapsed, avg_distance);
        }
    });
    
    // Wait for all threads to complete
    writer_handle.join().unwrap();
    physics_handle.join().unwrap();
    render_handle.join().unwrap();
    network_handle.join().unwrap();
    stats_handle.join().unwrap();
    
    // Print final state
    let final_buffer = buffer.lock();
    let final_players = final_buffer.read();
    
    println!("\nFinal player states (first 5):");
    for (i, player) in final_players.iter().take(5).enumerate() {
        println!("Player {}: pos({:.1}, {:.1}, {:.1}) rot({:.2}, {:.2}, {:.2}) cam:{} ctrl:{}", 
                 i,
                 player.location.x, player.location.y, player.location.z,
                 player.rotation.x, player.rotation.y, player.rotation.z,
                 player.camera_manager, player.controller);
    }
    
    println!("\nSimulation complete!");
}

// Add to Cargo.toml:
// [dependencies]
// parking_lot = "0.12"