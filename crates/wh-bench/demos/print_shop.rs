#[derive(Debug)]
pub enum Paper {
    Matte,
    Gloss,
    Card,
}

#[derive(Debug)]
pub struct Job {
    pub title: String,
    pub copies: u32,
    pub paper: Paper,
}

pub fn price(job: &Job) -> u32 {
    let unit = match job.paper {
        Paper::Matte => 4,
        Paper::Gloss => 6,
        Paper::Card => 11,
    };
    unit * job.copies
}

fn send_to_press(job: Job) {
    println!("pressing {} x{}", job.title, job.copies);
}

fn invoice(job: &Job) -> String {
    format!("{}: {} cents", job.title, price(job))
}

pub fn run_morning_batch(jobs: Vec<Job>) -> Vec<String> {
    let mut invoices = Vec::new();
    for job in jobs {
        send_to_press(job);
        invoices.push(invoice(&job));
    }
    invoices
}

pub fn summary(count: usize) -> String {
    format!("{count} jobs queued")
}
